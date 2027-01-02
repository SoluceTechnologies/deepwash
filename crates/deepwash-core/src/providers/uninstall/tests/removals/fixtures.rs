use std::fs;
use std::path::PathBuf;

use crate::applications::{Application, Identifier, Installed, Locked, Marking, Source, TraceKind};
use crate::exec::OwnerTools;
use crate::exec::apply_fixtures::{Applied, Workshop};
use crate::exec::owner_fixtures::{AGREEING_SUDO, MadeUpSystem};
use crate::model::{CancelToken, Item, Plan, PlanRecorder, Selection, Size, State, Target, Tool};
use crate::platform::{Dirs, Mounts, RunningPrograms};
use crate::providers::uninstall::Search;
use crate::providers::uninstall::computer::Computer;
use crate::providers::uninstall::guard::check_again;
use crate::providers::uninstall::provider::{scan_in, tell_what_root_does_not_see};
use crate::providers::uninstall::search::Surroundings;
use crate::safety::tests::fixtures::{GateOptions, build_gate_in, create_mount_table};
use crate::safety::{Guard, Reach, System};
use crate::scan::Walker;

pub const APT: &str = "name=; for name; do :; done; name=${name%:native}
printf '%s\\n' \"$*\" >> asked
going=; count=0
while read -r package version; do
  /bin/grep -q \"^$package \" installed || continue
  going=\"$going$package $version\n\"; count=$((count+1))
done < \"goes/$name\"
case \" $* \" in
  *' --simulate '*)
    echo \"0 upgraded, 0 newly installed, $count to remove and 3 not upgraded.\"
    printf \"$going\" | while read -r package version; do echo \"Remv $package [$version]\"; done ;;
  *)
    echo \"$name\" >> order
    printf \"$going\" | while read -r package version; do
      /bin/grep -v \"^$package \" installed > left; /bin/mv left installed
    done ;;
esac";

const DPKG_QUERY: &str = "while read -r name version marks; do
  printf 'installed\\t%s\\n' \"$name\"
done < installed
printf 'installed\\tdpkg\\nconfig-files\\tgone\\n'";
const INSTALLED: &str = "installed";

pub struct Removals {
    pub workshop: Workshop,
    pub system: MadeUpSystem,
    pub source: Source,
}

#[derive(Clone)]
pub struct View {
    pub made_up_offers: Vec<(String, Target)>,
    pub system: System,
    pub known: Option<Installed>,
    pub root: PathBuf,
    pub dirs: Dirs,
    pub source: Source,
    pub keep: Vec<PathBuf>,
    pub tools: OwnerTools,
    pub programs_are_known: bool,
}

impl Removals {
    pub fn with_apt() -> Self {
        let removals = Self::of(Source::Apt);
        removals.system.add_system_program("apt-get", APT);
        removals.system.add_system_program("dpkg-query", DPKG_QUERY);
        removals
    }

    pub fn of(source: Source) -> Self {
        let mut workshop = Workshop::new();
        let root = workshop.home.outer_folder().join("system");
        let system = MadeUpSystem::at(&root, &workshop.home.dirs.home);
        system.add_system_program("sudo", AGREEING_SUDO);
        for folder in ["goes", "files"] {
            fs::create_dir(system.root.join(folder)).unwrap();
        }
        workshop.owner_tools = system.tools();
        Self {
            workshop,
            system,
            source,
        }
    }

    pub fn install(&self, name: &str, marks: &str) -> &Self {
        self.append(INSTALLED, &format!("{name} 1.0 {marks}\n"));
        self.append(&format!("goes/{name}"), &format!("{name} 1.0\n"));
        self
    }

    pub fn needs(&self, name: &str, needed: &str) -> &Self {
        self.append(&format!("goes/{needed}"), &format!("{name} 1.0\n"));
        self
    }

    pub fn append(&self, file: &str, text: &str) {
        let file = self.system.root.join(file);
        let before = fs::read_to_string(&file).unwrap_or_default();
        fs::write(file, before + text).unwrap();
    }

    pub fn view(&self) -> View {
        View {
            made_up_offers: Vec::new(),
            system: System::Linux,
            known: None,
            root: self.system.root.clone(),
            dirs: self.workshop.home.dirs.clone(),
            source: self.source,
            keep: self.workshop.keep.clone(),
            tools: self.workshop.owner_tools.clone(),
            programs_are_known: true,
        }
    }

    pub fn scan(&self) -> Plan {
        self.view().scan()
    }

    pub fn find(&self, name: &str) -> Item {
        let plan = self.scan();
        let mut items = plan.items.into_iter();
        items.find(|item| item.label == name).unwrap()
    }

    pub fn explain(&self, name: &str) -> String {
        match self.find(name).state {
            State::Available => String::new(),
            State::Skipped(reason) | State::Protected(reason) => reason.text,
        }
    }

    pub fn apply(&mut self, names: &[&str]) -> Applied {
        self.workshop.plan = self.scan();
        self.apply_plan(names)
    }

    pub fn apply_plan(&mut self, names: &[&str]) -> Applied {
        let selection = self.select(names);
        let guard = self.view();
        self.workshop.guard_tool_with(Tool::Uninstall, guard);
        self.workshop.apply_selection(&selection, None, |_| {})
    }

    pub fn select(&self, names: &[&str]) -> Selection {
        let ids: Vec<String> = names.iter().map(|name| self.identify(name)).collect();
        let mut selection = Selection::default();
        selection
            .apply_flags(&self.workshop.plan, &ids, &[])
            .unwrap();
        selection
    }

    pub fn identify(&self, name: &str) -> String {
        let mut items = self.workshop.plan.items.iter();
        items.find(|item| item.label == name).unwrap().id.clone()
    }

    pub fn count_runs(&self) -> usize {
        self.system.read("order").lines().count()
    }
}

impl View {
    pub fn scan(&self) -> Plan {
        let (sender, receiver) = std::sync::mpsc::channel();
        tell_what_root_does_not_see(&self.tools, &sender);
        self.look(|computer| scan_in(computer, &sender));
        drop(sender);
        let (mut plan, mut recorder) = (Plan::default(), PlanRecorder::default());
        receiver
            .iter()
            .for_each(|event| recorder.record(&mut plan, event));
        plan.items.sort_by(|item, next| item.id.cmp(&next.id));
        plan
    }

    pub fn look<Answer>(&self, act: impl FnOnce(&Computer) -> Answer) -> Answer {
        let mut installed = self.known.clone().unwrap_or_else(|| self.list());
        if self.system == System::MacOs {
            let is_there = |place: &PathBuf| place.symlink_metadata().is_ok();
            let listed = &mut installed.applications;
            listed.retain(|one| one.place.as_ref().is_some_and(is_there));
        }
        let options = GateOptions {
            keep: self.keep.clone(),
            ..GateOptions::default()
        };
        let gate = build_gate_in(&self.dirs, options, &|| Ok(Some(self.dirs.home.clone())));
        let gate = gate.unwrap_or_else(|error| panic!("{error}"));
        let mounts = create_mount_table(&[]);
        let surroundings = Surroundings {
            system: self.system,
            reach: Reach::everywhere_from(&self.root),
            dirs: &self.dirs,
            mounts: Mounts::clone(&mounts),
            find_variable: &|name| {
                let is_told = self.system == System::Windows && name == "LOCALAPPDATA";
                is_told.then(|| self.dirs.home.join("AppData").join("Local").into())
            },
            has_full_disk_access: true,
        };
        let search = Search::build(surroundings, &installed);
        let search = search.unwrap_or_else(|problem| panic!("{problem:?}"));
        let programs = RunningPrograms::read().filter(|_| self.programs_are_known);
        act(&Computer {
            system: self.system,
            home: &self.dirs.home,
            installed: &installed,
            search: &search,
            gate: &gate,
            walker: &Walker::new(Some(1), mounts).unwrap(),
            tools: &self.tools,
            programs: programs.as_ref(),
            list_files: &|_, packages| Ok(self.list_files(packages)),
            offer_through_windows: &|application| self.offer_through_windows(application),
            cancel: &CancelToken::new(),
        })
    }

    fn offer_through_windows(&self, application: &Application) -> Result<Target, String> {
        let mut offers = self.made_up_offers.iter();
        let offer = offers.find(|(name, _)| *name == application.name);
        let (_, target) = offer.ok_or("made-up refusal")?;
        Ok(target.clone())
    }

    fn list(&self) -> Installed {
        let text = fs::read_to_string(self.root.join(INSTALLED)).unwrap_or_default();
        let mut installed = Installed::default();
        for line in text.lines() {
            let mut columns = line.split(' ');
            let (name, version) = (columns.next().unwrap(), columns.next().unwrap());
            let marks: Vec<&str> = columns.collect();
            let application = self.describe(name, version, &marks);
            if marks.contains(&"library") {
                installed.others.push(application);
            } else {
                installed.applications.push(application);
            }
        }
        if matches!(self.source, Source::Flatpak { .. }) {
            installed.readable_traces.insert(TraceKind::FlatpakData);
        }
        installed.finish(System::Linux, None)
    }

    fn describe(&self, name: &str, version: &str, marks: &[&str]) -> Application {
        let package = Identifier::Package(name.into());
        let identifiers = match self.source {
            Source::Snap => vec![Identifier::SnapName(name.into())],
            Source::Flatpak { .. } => {
                let identifier = name.split('/').next().unwrap();
                vec![Identifier::FlatpakId(identifier.into()), package]
            }
            _ => vec![package],
        };
        let mut place = marks.iter().filter_map(|mark| mark.strip_prefix("at="));
        Application {
            version: Some(version.into()),
            identifiers,
            size: Size::Estimated(1_000),
            marking: if marks.contains(&"needed") {
                Marking::Needed("its package says that the system needs it")
            } else {
                Marking::Ordinary
            },
            locked: marks.contains(&"locked").then_some(Locked::NoUninstaller),
            place: place.next().map(PathBuf::from),
            ..Application::new(self.source, name.into())
        }
    }

    fn list_files(&self, packages: &[&str]) -> Vec<PathBuf> {
        let files = packages.iter().map(|package| {
            let list = self.root.join("files").join(package);
            fs::read_to_string(list).unwrap_or_default()
        });
        let text: String = files.collect();
        text.lines().map(|file| self.root.join(file)).collect()
    }
}

impl Guard for View {
    fn still_ok(&self, item: &Item) -> Result<(), String> {
        self.look(|computer| check_again(item, computer))
            .map_err(|objection| objection.to_string())
    }
}
