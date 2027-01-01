const PACKAGE_MANAGER: &str = "it installs and removes programs";
const ADMINISTRATOR_RIGHTS: &str = "it gives administrator rights";
const NETWORK: &str = "it connects the computer to the network";
const LOGIN_PAGE: &str = "it shows the login page";
const DESKTOP: &str = "the desktop needs it";
const START: &str = "the computer needs it to start";
const KERNEL: &str = "it holds the kernel that runs";
const SHELL: &str = "it holds the shell of this account";
pub(super) const HOLDS_DEEPWASH: &str = "it holds Deepwash itself";

pub(in crate::safety) type PackageRow = (&'static str, &'static str);

pub(crate) const NEEDED_FILES: &[PackageRow] = &[
    ("/usr/bin/apt-get", PACKAGE_MANAGER),
    ("/usr/bin/dpkg", PACKAGE_MANAGER),
    ("/usr/bin/dnf", PACKAGE_MANAGER),
    ("/usr/bin/rpm", PACKAGE_MANAGER),
    ("/usr/bin/zypper", PACKAGE_MANAGER),
    ("/usr/bin/pacman", PACKAGE_MANAGER),
    ("/usr/bin/snap", PACKAGE_MANAGER),
    ("/usr/bin/sudo", ADMINISTRATOR_RIGHTS),
    ("/sbin/init", START),
    ("/boot/vmlinuz-{kernel}", KERNEL),
    ("/lib/modules/{kernel}", KERNEL),
    ("/etc/systemd/system/display-manager.service", LOGIN_PAGE),
    ("/usr/share/wayland-sessions/*", DESKTOP),
    ("/usr/share/xsessions/*", DESKTOP),
    ("{shell}", SHELL),
    ("{deepwash}", HOLDS_DEEPWASH),
];

pub(crate) const REASON_OF_COMPULSORY_PARTS: &str = DESKTOP;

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
    ("grub-*", START),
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
    ("systemd", START),
    ("grub", START),
    ("refind", START),
];
