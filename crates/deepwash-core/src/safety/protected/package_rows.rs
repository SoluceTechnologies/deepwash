const PACKAGE_MANAGER: &str = "it installs and removes programs";
const ADMINISTRATOR_RIGHTS: &str = "it gives administrator rights";
const NETWORK: &str = "it connects the computer to the network";
const LOGIN_PAGE: &str = "it shows the login page";
const DESKTOP: &str = "the desktop needs it";
const START: &str = "the computer needs it to start";
const ROOT_DISK: &str = "it may open the disk that holds the system";
const KERNEL: &str = "it holds the kernel that runs";
const SECURITY: &str = "it shows whether the computer is protected";
const DELETES_CONTAINERS: &str =
    "its uninstaller also deletes every container, image and volume of Docker";
const RUNTIME: &str = "programs made with it cannot start without it";
const PERHAPS_KERNEL: &str = "it may hold the kernel that runs";
const SHELL: &str = "it holds the shell of this account or of the administrator";
const PERHAPS_SHELL: &str = "it may hold the shell of this account or of the administrator";
pub(super) const HOLDS_DEEPWASH: &str = "it holds Deepwash itself";

pub(in crate::safety) type PackageRow = (&'static str, &'static str);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Lock {
    Nothing,
    Everything,
    OwnersOf(&'static [&'static str], &'static str),
    PackagesOfItsNames(&'static str),
}

pub(crate) struct NeededFile {
    pub places: &'static [&'static str],
    pub reason: &'static str,
    pub without_owner: Lock,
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
        without_owner: Lock::Everything,
    },
    NeededFile {
        places: &["/usr/bin/sudo"],
        reason: ADMINISTRATOR_RIGHTS,
        without_owner: Lock::Nothing,
    },
    NeededFile {
        places: &["/sbin/init"],
        reason: START,
        without_owner: Lock::Nothing,
    },
    NeededFile {
        places: &["/boot/vmlinuz-{kernel}", "/lib/modules/{kernel}"],
        reason: KERNEL,
        without_owner: Lock::OwnersOf(
            &["/boot/*", "/lib/modules/*", "/usr/lib/modules/*"],
            PERHAPS_KERNEL,
        ),
    },
    NeededFile {
        places: &["/etc/systemd/system/display-manager.service"],
        reason: LOGIN_PAGE,
        without_owner: Lock::Nothing,
    },
    NeededFile {
        places: &["/usr/share/wayland-sessions/*", "/usr/share/xsessions/*"],
        reason: DESKTOP,
        without_owner: Lock::Nothing,
    },
    NeededFile {
        places: &["{shell}"],
        reason: SHELL,
        without_owner: Lock::PackagesOfItsNames(PERHAPS_SHELL),
    },
    NeededFile {
        places: &["{deepwash}"],
        reason: HOLDS_DEEPWASH,
        without_owner: Lock::Nothing,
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

pub(in crate::safety) const REGISTERED: &[PackageRow] = &[
    ("Docker Desktop", DELETES_CONTAINERS),
    ("Microsoft Visual C++ *", RUNTIME),
];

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
    ("initramfs-tools", START),
    ("initramfs-tools-core", START),
    ("dracut", START),
    ("dracut-core", START),
    ("cryptsetup", ROOT_DISK),
    ("cryptsetup-initramfs", ROOT_DISK),
    ("lvm2", ROOT_DISK),
    ("mdadm", ROOT_DISK),
    ("zfs-initramfs", ROOT_DISK),
    ("grub-common", START),
    ("grub-efi", START),
    ("grub-efi-*", START),
    ("grub-pc", START),
    ("grub-pc-bin", START),
    ("grub-ieee1275", START),
    ("grub-ieee1275-bin", START),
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
    ("dracut", START),
    ("cryptsetup", ROOT_DISK),
    ("lvm2", ROOT_DISK),
    ("mdadm", ROOT_DISK),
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
    ("systemd", START),
    ("mkinitcpio", START),
    ("dracut", START),
    ("booster", START),
    ("cryptsetup", ROOT_DISK),
    ("lvm2", ROOT_DISK),
    ("mdadm", ROOT_DISK),
    ("grub", START),
    ("refind", START),
];
