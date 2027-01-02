#!/bin/sh
set -eu

LAST_LINE="THE REAL REMOVAL WAS CHECKED TO THE END"
APPLICATION=htop
NEEDS_IT=needs-htop
NEIGHBOUR=htop-neighbour
TREES=$(mktemp -d)

write_files() {
  mkdir -p "$TREES/$1/usr/share/applications" "$TREES/$1/usr/share/$1"
  printf '[Desktop Entry]\nType=Application\nName=%s\nExec=true\n' "$1" \
    > "$TREES/$1/usr/share/applications/$1.desktop"
  echo "made up" > "$TREES/$1/usr/share/$1/file"
}

install_deb() {
  mkdir "$TREES/$1/DEBIAN"
  {
    printf 'Package: %s\nVersion: 1.0\nArchitecture: all\n' "$1"
    printf 'Maintainer: Nobody <nobody@example.org>\nDescription: made up\n'
    test -z "$2" || printf 'Depends: %s\n' "$2"
  } > "$TREES/$1/DEBIAN/control"
  dpkg-deb --root-owner-group --build "$TREES/$1" "$TREES/$1.deb"
  dpkg --install "$TREES/$1.deb"
}

install_rpm() {
  {
    printf 'Name: %s\nVersion: 1.0\nRelease: 1\nSummary: made up\n' "$1"
    printf 'License: MIT\nBuildArch: noarch\n'
    test -z "$2" || printf 'Requires: %s\n' "$2"
    printf '%%description\nmade up\n'
    printf '%%install\nmkdir -p %%{buildroot}\ncp -a "%s/." %%{buildroot}\n' "$TREES/$1"
    printf '%%files\n/usr/share/applications/%s.desktop\n/usr/share/%s\n' "$1" "$1"
  } > "$TREES/$1.spec"
  rpmbuild -bb --define "_topdir $TREES/rpm" "$TREES/$1.spec"
  rpm --install --nosignature "$TREES/rpm/RPMS/noarch/$1-1.0-1.noarch.rpm"
}

install_pacman_package() {
  {
    printf 'pkgname = %s\npkgbase = %s\npkgver = 1.0-1\npkgdesc = made up\n' "$1" "$1"
    printf 'url = https://example.org\nbuilddate = 1700000000\npackager = Nobody\n'
    printf 'size = 100\narch = any\n'
    test -z "$2" || printf 'depend = %s\n' "$2"
  } > "$TREES/$1/.PKGINFO"
  bsdtar -cf "$TREES/$1-1.0-1-any.pkg.tar" -C "$TREES/$1" .PKGINFO usr
  pacman --upgrade --noconfirm "$TREES/$1-1.0-1-any.pkg.tar"
}

run_test() {
  set -- "$@" DEEPWASH_REAL_OWNER_TOOLS=1 "DEEPWASH_REAL_REMOVAL=$ID" \
    "DEEPWASH_REAL_REMOVAL_STAYS=$STAYS" "$TEST" --nocapture --test-threads=1
  if test "$ACCOUNT" = ordinary; then
    set -- sudo --set-home --user tester \
      env -u SUDO_COMMAND -u SUDO_GID -u SUDO_UID -u SUDO_USER "$@"
  else
    set -- env "$@"
  fi
  "$@" > "$TREES/output" 2>&1 || { cat "$TREES/output"; exit 1; }
  cat "$TREES/output"
  grep -Fx "$LAST_LINE" "$TREES/output" > /dev/null
}

touch /this-machine-may-lose-everything
write_files "$NEEDS_IT"
write_files "$NEIGHBOUR"
case $SOURCE in
  apt)
    apt-get update
    apt-get install --yes --no-install-recommends "$APPLICATION" sudo
    install_deb "$NEEDS_IT" "$APPLICATION"
    install_deb "$NEIGHBOUR" ""
    ID="application:apt:$APPLICATION"
    GOES_TOO=$NEEDS_IT
    STAYS=$NEIGHBOUR
    ;;
  dnf | zypper)
    if test "$SOURCE" = dnf; then
      dnf5 install --assumeyes "$APPLICATION" sudo rpm-build shadow-utils
    else
      zypper --non-interactive --gpg-auto-import-keys install \
        "$APPLICATION" sudo rpm-build shadow
    fi
    install_rpm "$NEEDS_IT" "$APPLICATION"
    install_rpm "$NEIGHBOUR" ""
    ID="application:$SOURCE:$APPLICATION.$(uname -m)"
    GOES_TOO=$NEEDS_IT.noarch
    STAYS=$NEIGHBOUR.noarch
    ;;
  pacman)
    pacman --sync --refresh --sysupgrade --noconfirm "$APPLICATION" sudo
    install_pacman_package "$NEEDS_IT" "$APPLICATION"
    install_pacman_package "$NEIGHBOUR" ""
    ID="application:pacman:$APPLICATION"
    GOES_TOO=
    STAYS=$NEIGHBOUR
    ;;
  *)
    echo "nobody knows how to fill a machine for '$SOURCE'"
    exit 1
    ;;
esac

if test "$ACCOUNT" = ordinary; then
  useradd --create-home tester
  mkdir -p /etc/sudoers.d
  printf 'Defaults:tester !targetpw, verifypw=any\ntester ALL=(ALL) NOPASSWD: ALL\n' \
    > /etc/sudoers.d/throwaway
  chmod 440 /etc/sudoers.d/throwaway
fi

if test "$SOURCE" = pacman; then
  run_test DEEPWASH_REAL_REMOVAL_IS_REFUSED=1
  pacman --remove --noconfirm "$NEEDS_IT"
fi
run_test "DEEPWASH_REAL_REMOVAL_GOES_TOO=$GOES_TOO"
