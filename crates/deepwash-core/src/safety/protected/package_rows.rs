const PACKAGE_MANAGER: &str = "it installs and removes programs";
const ADMINISTRATOR_RIGHTS: &str = "it gives administrator rights";
const NETWORK: &str = "it connects the computer to the network";
const LOGIN_PAGE: &str = "it shows the login page";
const DESKTOP: &str = "the desktop needs it";
const START: &str = "the computer needs it to start";
const KERNEL: &str = "it holds the kernel that runs";
const SECURITY: &str = "it shows whether the computer is protected";
const RUNTIME: &str = "programs made with it cannot start without it";
const SHELL: &str = "it holds the shell of this account";
pub(super) const HOLDS_DEEPWASH: &str = "it holds Deepwash itself";

pub(in crate::safety) type PackageRow = (&'static str, &'static str);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Owner {
    MayBeNobody,
    MustBeKnownWhenPresent,
    MustBeKnown,
}

pub(crate) struct NeededFile {
    pub places: &'static [&'static str],
    pub reason: &'static str,
    pub owner: Owner,
}

pub(crate) const NEEDED_FILES: &[NeededFile] = &[
    NeededFile {
        places: &[
            "/usr/bin/apt-get",
            "/usr/bin/dpkg",
            "/usr/bin/dnf",
            "/usr/bin/rpm",
            "/usr/bin/zypper",
            "/usr/bin/pacman",
            "/usr/bin/snap",
        ],
        reason: PACKAGE_MANAGER,
        owner: Owner::MustBeKnown,
    },
    NeededFile {
        places: &["/usr/bin/sudo"],
        reason: ADMINISTRATOR_RIGHTS,
        owner: Owner::MustBeKnownWhenPresent,
    },
    NeededFile {
        places: &["/sbin/init", "/usr/sbin/init"],
        reason: START,
        owner: Owner::MustBeKnownWhenPresent,
    },
    NeededFile {
        places: &[
            "/boot/vmlinuz-{kernel}",
            "/lib/modules/{kernel}",
            "/usr/lib/modules/{kernel}",
        ],
        reason: KERNEL,
        owner: Owner::MustBeKnown,
    },
    NeededFile {
        places: &["/etc/systemd/system/display-manager.service"],
        reason: LOGIN_PAGE,
        owner: Owner::MustBeKnownWhenPresent,
    },
    NeededFile {
        places: &["/usr/share/wayland-sessions/*", "/usr/share/xsessions/*"],
        reason: DESKTOP,
        owner: Owner::MayBeNobody,
    },
    NeededFile {
        places: &["{shell}", "/bin/{shell}", "/usr/bin/{shell}"],
        reason: SHELL,
        owner: Owner::MustBeKnown,
    },
    NeededFile {
        places: &["{deepwash}"],
        reason: HOLDS_DEEPWASH,
        owner: Owner::MayBeNobody,
    },
];

pub(crate) const COMPULSORY_PART: &str = "it is a part of your desktop";

pub(in crate::safety) const STORE: &[PackageRow] = &[
    ("Microsoft.WindowsStore_8wekyb3d8bbwe", PACKAGE_MANAGER),
    (
        "Microsoft.DesktopAppInstaller_8wekyb3d8bbwe",
        PACKAGE_MANAGER,
    ),
    ("Microsoft.SecHealthUI_8wekyb3d8bbwe", SECURITY),
];

pub(in crate::safety) const REGISTERED: &[PackageRow] = &[("Microsoft Visual C++ *", RUNTIME)];

pub(in crate::safety) const DEBIAN: &[PackageRow] = &[
    ("apt", PACKAGE_MANAGER),
    ("dpkg", PACKAGE_MANAGER),
    ("snapd", PACKAGE_MANAGER),
    ("sudo", ADMINISTRATOR_RIGHTS),
    ("sudo-rs", ADMINISTRATOR_RIGHTS),
    ("network-manager", NETWORK),
    ("netplan.io", NETWORK),
    ("ifupdown", NETWORK),
    ("systemd-resolved", NETWORK),
    ("wpasupplicant", NETWORK),
    ("iwd", NETWORK),
    ("connman", NETWORK),
    ("gdm3", LOGIN_PAGE),
    ("lightdm", LOGIN_PAGE),
    ("sddm", LOGIN_PAGE),
    ("gnome-shell", DESKTOP),
    ("plasma-desktop", DESKTOP),
    ("plasma-workspace", DESKTOP),
    ("cinnamon", DESKTOP),
    ("xfce4-session", DESKTOP),
    ("libc6", START),
    ("systemd", START),
    ("systemd-sysv", START),
    ("systemd-boot*", START),
    ("grub-common", START),
    ("grub-efi", START),
    ("grub-efi-*", START),
    ("grub-pc", START),
    ("grub-pc-bin", START),
    ("grub2-common", START),
    ("shim-signed", START),
];

pub(in crate::safety) const RPM: &[PackageRow] = &[
    ("dnf", PACKAGE_MANAGER),
    ("dnf5", PACKAGE_MANAGER),
    ("rpm", PACKAGE_MANAGER),
    ("zypper", PACKAGE_MANAGER),
    ("libzypp", PACKAGE_MANAGER),
    ("snapd", PACKAGE_MANAGER),
    ("sudo", ADMINISTRATOR_RIGHTS),
    ("NetworkManager", NETWORK),
    ("systemd-networkd", NETWORK),
    ("systemd-resolved", NETWORK),
    ("wicked", NETWORK),
    ("wpa_supplicant", NETWORK),
    ("iwd", NETWORK),
    ("gdm", LOGIN_PAGE),
    ("lightdm", LOGIN_PAGE),
    ("sddm", LOGIN_PAGE),
    ("gnome-shell", DESKTOP),
    ("plasma-desktop", DESKTOP),
    ("plasma-workspace", DESKTOP),
    ("plasma6-desktop", DESKTOP),
    ("plasma6-workspace", DESKTOP),
    ("cinnamon", DESKTOP),
    ("xfce4-session", DESKTOP),
    ("glibc", START),
    ("systemd", START),
    ("systemd-boot*", START),
    ("grub2*", START),
    ("shim*", START),
];

pub(in crate::safety) const PACMAN: &[PackageRow] = &[
    ("pacman", PACKAGE_MANAGER),
    ("sudo", ADMINISTRATOR_RIGHTS),
    ("sudo-rs", ADMINISTRATOR_RIGHTS),
    ("opendoas", ADMINISTRATOR_RIGHTS),
    ("networkmanager", NETWORK),
    ("connman", NETWORK),
    ("dhcpcd", NETWORK),
    ("iwd", NETWORK),
    ("netctl", NETWORK),
    ("wpa_supplicant", NETWORK),
    ("gdm", LOGIN_PAGE),
    ("lightdm", LOGIN_PAGE),
    ("sddm", LOGIN_PAGE),
    ("gnome-shell", DESKTOP),
    ("plasma-desktop", DESKTOP),
    ("plasma-workspace", DESKTOP),
    ("cinnamon", DESKTOP),
    ("xfce4-session", DESKTOP),
    ("glibc", START),
    ("linux", START),
    ("linux-hardened", START),
    ("linux-lts", START),
    ("linux-zen", START),
    ("systemd", START),
    ("grub", START),
    ("refind", START),
];
