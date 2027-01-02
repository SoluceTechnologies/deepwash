use super::{Folder, LINUX_AND_MACOS, SYSTEMS, check_each};
use crate::safety::System;

const ON_EVERY_SYSTEM: [Folder; 6] = [
    Folder {
        caches: &[".kube/cache/discovery", ".kube/cache/http"],
        stays: &[
            ".kube/cache/kubelogin/auth.json",
            ".kube/cache/oidc-login/1a2b",
            ".kube/config",
            ".kube/config.d/work.yaml",
        ],
    },
    Folder {
        caches: &[".azure/logs/az.log"],
        stays: &[
            ".azure/azureProfile.json",
            ".azure/config",
            ".azure/msal_token_cache.json",
            ".azure/service_principal_entries.json",
        ],
    },
    Folder {
        caches: &[".sonar/cache"],
        stays: &[".sonar/ssl/keystore.p12", ".sonar/ssl/truststore.p12"],
    },
    Folder {
        caches: &[
            ".minikube/cache/iso",
            ".minikube/cache/kic",
            ".minikube/cache/linux",
            ".minikube/cache/preloaded-tarball",
        ],
        stays: &[
            ".minikube/ca.key",
            ".minikube/cache/images/amd64/mine_latest",
            ".minikube/config/config.json",
            ".minikube/machines/minikube/minikube.rawdisk",
            ".minikube/profiles/minikube/client.key",
        ],
    },
    Folder {
        caches: &[".vagrant.d/tmp"],
        stays: &[
            ".vagrant.d/boxes/debian/0/amd64/libvirt/box.img",
            ".vagrant.d/data/machine-index/index",
            ".vagrant.d/gems/3.4.0/gems/vagrant-tool/tool.rb",
            ".vagrant.d/insecure_private_key",
            ".vagrant.d/plugins.json",
        ],
    },
    Folder {
        caches: &[".cache/actcache"],
        stays: &[
            ".actrc",
            ".cache/act/1a2b/hostexecutor/letter",
            ".config/act/actrc",
        ],
    },
];
const ON_LINUX_AND_MACOS: [Folder; 3] = [
    Folder {
        caches: &[".terraform.d/plugin-cache/registry.terraform.io"],
        stays: &[
            ".terraform.d/credentials.tfrc.json",
            ".terraform.d/plugins/example.com/mine/tool/1.0.0/linux_amd64/tool",
            ".terraformrc",
            "Projects/network/terraform.tfstate",
        ],
    },
    Folder {
        caches: &[".config/gcloud/logs/2027.01.01"],
        stays: &[
            ".config/gcloud/application_default_credentials.json",
            ".config/gcloud/configurations/config_default",
            ".config/gcloud/credentials.db",
            ".config/gcloud/legacy_credentials/person/adc.json",
        ],
    },
    Folder {
        caches: &[".cache/gh"],
        stays: &[
            ".config/gh/config.yml",
            ".config/gh/hosts.yml",
            ".local/share/gh/extensions/gh-tool/gh-tool",
            ".local/state/gh/state.yml",
        ],
    },
];
const ON_LINUX: [Folder; 5] = [
    Folder {
        caches: &[".cache/helm/content", ".cache/helm/repository"],
        stays: &[
            ".cache/helm/plugins/one/plugin.yaml",
            ".config/helm/registry/config.json",
            ".config/helm/repositories.yaml",
            ".local/share/helm/plugins/one/plugin.yaml",
        ],
    },
    Folder {
        caches: &[".cache/mise"],
        stays: &[
            ".config/mise/config.toml",
            ".local/share/mise/http-tarballs/1a2b/bin/tool",
            ".local/share/mise/installs/node/24/bin/node",
            ".local/state/mise/trusted-configs/one",
        ],
    },
    Folder {
        caches: &[
            ".cache/trivy/db",
            ".cache/trivy/fanal",
            ".cache/trivy/java-db",
        ],
        stays: &[".cache/trivy/other/entry", ".trivy/plugins/one/plugin.yaml"],
    },
    Folder {
        caches: &[".cache/lima/download"],
        stays: &[
            ".cache/lima/other/entry",
            ".lima/_config/user",
            ".lima/default/disk",
        ],
    },
    Folder {
        caches: &[".cache/Homebrew/downloads"],
        stays: &[
            ".cache/Homebrew/Logs/tool/01.make",
            ".cache/Homebrew/api/formula.jws.json",
            ".cache/Homebrew/tool--git/HEAD",
            ".homebrew/trust.json",
            ".linuxbrew/Cellar/tool/1.0/bin/tool",
        ],
    },
];
const ON_MACOS: [Folder; 5] = [
    Folder {
        caches: &[
            "Library/Caches/helm/content",
            "Library/Caches/helm/repository",
        ],
        stays: &[
            "Library/Caches/helm/plugins/one/plugin.yaml",
            "Library/Preferences/helm/registry/config.json",
            "Library/helm/plugins/one/plugin.yaml",
        ],
    },
    Folder {
        caches: &["Library/Caches/mise"],
        stays: &[
            ".local/share/mise/installs/node/24/bin/node",
            ".local/state/mise/trusted-configs/one",
        ],
    },
    Folder {
        caches: &[
            "Library/Caches/trivy/db",
            "Library/Caches/trivy/fanal",
            "Library/Caches/trivy/java-db",
        ],
        stays: &["Library/Caches/trivy/other/entry"],
    },
    Folder {
        caches: &["Library/Caches/lima/download"],
        stays: &[".lima/default/disk", "Library/Caches/lima/other/entry"],
    },
    Folder {
        caches: &["Library/Caches/Homebrew/downloads"],
        stays: &[
            "Library/Caches/Homebrew/api/formula.jws.json",
            "Library/Caches/Homebrew/tool--git/HEAD",
            "Library/Logs/Homebrew/tool/01.make",
        ],
    },
];
const ON_WINDOWS: [Folder; 3] = [
    Folder {
        caches: &[
            "AppData/Local/trivy/db",
            "AppData/Local/trivy/fanal",
            "AppData/Local/trivy/java-db",
        ],
        stays: &["AppData/Local/trivy/trivy.exe"],
    },
    Folder {
        caches: &["AppData/Local/lima/download"],
        stays: &[".lima/default/disk", "AppData/Local/lima/bin/limactl.exe"],
    },
    Folder {
        caches: &[],
        stays: &[
            "AppData/Local/GitHub CLI/extensions/gh-tool/gh-tool.exe",
            "AppData/Local/mise/installs/node/24/node.exe",
            "AppData/Roaming/GitHub CLI/hosts.yml",
            "AppData/Roaming/gcloud/credentials.db",
            "AppData/Roaming/terraform.d/credentials.tfrc.json",
        ],
    },
];

#[test]
fn credentials_machines_and_programs_beside_the_caches_of_tools_stay() {
    check_each(&SYSTEMS, &ON_EVERY_SYSTEM);
    check_each(&LINUX_AND_MACOS, &ON_LINUX_AND_MACOS);
    check_each(&[System::Linux], &ON_LINUX);
    check_each(&[System::MacOs], &ON_MACOS);
    check_each(&[System::Windows], &ON_WINDOWS);
}
