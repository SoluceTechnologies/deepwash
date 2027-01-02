pub const PLACES_OF_TOOLS: &[(&str, &str)] = &[
    (
        "%LOCALAPPDATA%/ms-playwright",
        "the browsers that Playwright downloads, one folder for each, and its list of links to them",
    ),
    (
        "%LOCALAPPDATA%/vcpkg/archives",
        "the packages that vcpkg built, as archives",
    ),
    (
        "%APPDATA%/vcpkg/archives",
        "the packages that vcpkg built, as archives, when the other place cannot be used",
    ),
    (
        "~/.arduino15/staging",
        "the archives that the Arduino tools download. The installed platforms are in 'packages', beside it",
    ),
    (
        "%LOCALAPPDATA%/Arduino15/staging",
        "the archives that the Arduino tools download. The installed platforms are in 'packages', beside it",
    ),
    (
        "%LOCALAPPDATA%/arduino",
        "the compiled cores and sketches of arduino-cli. The sketches themselves are in the folder of documents",
    ),
    (
        "~/Library/Developer/Xcode/DerivedData/*",
        "the indexes, logs and build products of each project. The archives are in 'Archives', beside it",
    ),
    (
        "~/.expo/expo-go",
        "the answers of the servers that the Expo tool keeps. The session is in state.json, beside it",
    ),
    (
        "~/.local/share/Trash",
        "what a person threw away. It may be the only copy, so the rule is data",
    ),
    (
        "~/.Trash",
        "what a person threw away. It may be the only copy, so the rule is data",
    ),
    (
        "%LOCALAPPDATA%/JetBrains/*/log",
        "the logs of each version. The local history and the caches that it needs are beside it",
    ),
    (
        "~/.local/share/zed/logs/*",
        "the logs of Zed. Its database is in 'db', beside 'logs'",
    ),
    (
        "%LOCALAPPDATA%/Zed/logs/*",
        "the logs of Zed. Its database is in 'db', beside 'logs'",
    ),
    (
        "%LOCALAPPDATA%/Sublime Text",
        "the caches and the index of Sublime Text. The session and the settings are in %APPDATA%",
    ),
    (
        "~/.kube/cache/discovery",
        "the lists of resources that kubectl reads from each server. Other programs keep login tokens in folders beside it",
    ),
    (
        "~/.kube/cache/http",
        "the answers of the servers that kubectl keeps. Other programs keep login tokens in folders beside it",
    ),
    (
        "~/.minikube/cache/iso",
        "the disk images that minikube downloads. The machines and their keys are beside 'cache'",
    ),
    (
        "~/.minikube/cache/kic",
        "the base images that minikube downloads. The machines and their keys are beside 'cache'",
    ),
    (
        "~/.minikube/cache/linux",
        "the programs of Kubernetes that minikube downloads for its machines",
    ),
    (
        "~/.minikube/cache/preloaded-tarball",
        "the archives of images that minikube downloads. What a person added is in 'images', beside it",
    ),
    (
        "%LOCALAPPDATA%/lima/download",
        "the disk images that Lima downloads. The machines are in ~/.lima",
    ),
    (
        "~/.vagrant.d/tmp",
        "the downloads of boxes that did not end, and exports that failed. The boxes are in 'boxes', beside it",
    ),
    (
        "%LOCALAPPDATA%/trivy/db",
        "the list of weaknesses that Trivy downloads",
    ),
    (
        "%LOCALAPPDATA%/trivy/fanal",
        "the results of earlier scans of Trivy",
    ),
    (
        "%LOCALAPPDATA%/trivy/java-db",
        "the list of Java packages that Trivy downloads",
    ),
    (
        "~/.azure/logs/*",
        "the logs of the Azure CLI. The tokens are beside 'logs'",
    ),
    (
        "~/.config/gcloud/logs/*",
        "the logs of the Google Cloud CLI, one folder for each day. The credentials are beside 'logs'",
    ),
    (
        "%LOCALAPPDATA%/CrashDumps/*",
        "the dumps that Windows writes when a program crashes, 10 at most, once an administrator asked for them",
    ),
    (
        "%LOCALAPPDATA%/Temp/*",
        "the temporary files of every program. A file opened from an archive is edited there, so the rule is costly and never ticked",
    ),
];
