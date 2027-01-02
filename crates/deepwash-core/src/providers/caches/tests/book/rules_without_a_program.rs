pub const RULES_WITHOUT_A_PROGRAM: &[(&str, &str)] = &[
    (
        "hugging-face-models",
        "any Python program may read these models, and the rule is not ticked",
    ),
    (
        "torch-models",
        "any Python program may read these models, and the rule is not ticked",
    ),
    (
        "opencode-logs",
        "a running OpenCode changes its log every day, so that one is not ticked",
    ),
    (
        "claude-code-logs",
        "each session has its own log, and one of the last days is not ticked",
    ),
    (
        "codex-logs",
        "a running Codex changes its log every day, so that one is not ticked",
    ),
    (
        "copilot-cli-logs",
        "each session has its own log, and one of the last days is not ticked",
    ),
    (
        "jetbrains-logs",
        "a running program changes its log every day, so that one is not ticked",
    ),
    (
        "zed-logs",
        "a running Zed changes its log every day, so that one is not ticked",
    ),
    (
        "yarn-cache",
        "Yarn runs as node, and it downloads a package that is missing. The rule is not ticked",
    ),
    (
        "yarn-berry-cache",
        "Yarn runs as node, and it downloads a package that is missing. The rule is not ticked",
    ),
    (
        "corepack-cache",
        "Corepack runs as node, and it downloads a version that is missing",
    ),
    (
        "node-gyp-cache",
        "node-gyp runs as node, and a build that loses the headers fails and passes the next time",
    ),
    (
        "nvm-cache",
        "nvm is a function of the shell, and an installation that loses its archive is started again",
    ),
    (
        "electron-downloads",
        "the installation runs as node, and it downloads an archive that is missing",
    ),
    (
        "prisma-engines",
        "Prisma runs as node, from the copy of the engine in the project",
    ),
    (
        "playwright-browsers",
        "any program of a project may start these browsers, and they run from the cache itself, so \
         a running one is found there",
    ),
    (
        "puppeteer-browsers",
        "any script may start these browsers, and they run from the cache itself, so a running one \
         is found there",
    ),
    (
        "cypress-browsers",
        "Cypress runs from the cache itself, so a running one is found there",
    ),
    (
        "gradle-cache",
        "Gradle runs as java, as many other programs do. Its caution says to stop it first",
    ),
    (
        "maven-repository",
        "Maven runs as java, as many other programs do. The rule is data and never ticked",
    ),
    (
        "coursier-cache",
        "sbt and the build servers run as java. Its caution says to close them first",
    ),
    (
        "bundler-cache",
        "Bundler runs as ruby, and it downloads a gem that is missing",
    ),
    (
        "rubygems-cache",
        "RubyGems runs as ruby, and it reads the lists again when they are missing",
    ),
    (
        "rbenv-cache",
        "rbenv is a script of the shell, and an installation that loses its archive is started again",
    ),
    (
        "composer-cache",
        "Composer runs as php, and it downloads a package that is missing",
    ),
    (
        "nuget-http-cache",
        "NuGet asks the server again for an answer that is missing",
    ),
    (
        "hex-cache",
        "Hex runs inside the Erlang machine, as every Elixir program does, and it downloads a package that is missing",
    ),
    (
        "android-build-cache",
        "no version of the Android plugin since 2020 uses it, and the older ones run as java",
    ),
    (
        "android-studio-logs",
        "a running Android Studio changes its log every day, so that one is not ticked",
    ),
    (
        "cocoapods-cache",
        "CocoaPods runs as ruby, and it downloads a pod that is missing",
    ),
    (
        "expo-cache",
        "Expo runs as node, and it downloads what is missing",
    ),
    (
        "pyenv-cache",
        "pyenv is a script of the shell, and an installation that loses its archive is started again",
    ),
    (
        "homebrew-downloads",
        "Homebrew is a script of the shell that starts ruby, and it downloads a file that is missing",
    ),
    (
        "lima-cache",
        "a machine that runs keeps limactl open, and it runs from its own disk, not from the download",
    ),
    (
        "sonar-cache",
        "the scanner runs as java, often from this cache itself, so a running one is found there",
    ),
    (
        "azure-cli-logs",
        "the Azure CLI runs as python, and a log of the last days is not ticked",
    ),
    (
        "gcloud-logs",
        "the Google Cloud CLI runs as python, and a log of the last days is not ticked",
    ),
    (
        "minecraft-logs",
        "Minecraft runs as java, as many other programs do. The rule is data and never ticked",
    ),
    (
        "obs-logs",
        "a running OBS Studio changes its log every day, so that one is not ticked",
    ),
    (
        "journal-vacuum",
        "the service of the journal always runs, and the command leaves its active files",
    ),
    (
        "snap-old-revisions",
        "a program named snap runs in every session of a desktop, and the service does one change \
         at a time",
    ),
    (
        "nix-garbage",
        "programs run from the store itself, and the command keeps what a root reaches",
    ),
    (
        "rpm-ostree-clean",
        "the service has the name of the program and stays for a while, and the command asks it",
    ),
    (
        "component-store",
        "its page names no program that must be closed",
    ),
    (
        "system-caches",
        "any program may have made one, and Apple asks each to go on without it. A program that \
         runs from there is found",
    ),
    (
        "windows-temp",
        "any program may write there, and a file that one holds open is not removed",
    ),
    (
        "thumbnails",
        "every file manager reads them, and makes a picture again when it is missing",
    ),
    (
        "mesa-shader-cache",
        "every program that draws uses it, and compiles a shader again when it is missing",
    ),
    (
        "nvidia-shader-cache",
        "every program that draws uses it, and the driver fills an empty one again",
    ),
    (
        "error-reports",
        "the program that made a report has crashed, and a report of the last days is not ticked",
    ),
    (
        "user-temp",
        "any program may write there. One that runs from there is found, and the rule is not ticked",
    ),
    ("trash", "the Trash belongs to no program"),
    (
        "recycle-bin",
        "Windows empties its Recycle Bin itself, whatever runs",
    ),
];
