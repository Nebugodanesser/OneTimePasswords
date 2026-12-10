#!/bin/sh
# Build the Fedora RPM packages for OneTimePasswords.
#
# Usage: packaging/fedora/build-rpm.sh [rpmbuild arguments...]
#
# Packages are written to target/rpm/RPMS. Override the working directory with
# RPM_TOPDIR=/path/to/rpmbuild.
set -eu

repo_root=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
cd "$repo_root"

version=$(awk -F'"' '/^version[[:space:]]*=/ { print $2; exit }' Cargo.toml)
if [ -z "$version" ]; then
    echo "error: cannot determine version from Cargo.toml" >&2
    exit 1
fi

topdir=${RPM_TOPDIR:-$repo_root/target/rpm}
mkdir -p "$topdir/BUILD" "$topdir/BUILDROOT" "$topdir/RPMS" \
    "$topdir/SOURCES" "$topdir/SPECS" "$topdir/SRPMS"

source_name="OneTimePasswords-$version.tar.gz"
archive_ref=${SOURCE_REF:-HEAD}
git archive --format=tar.gz --prefix="OneTimePasswords-$version/" \
    -o "$topdir/SOURCES/$source_name" "$archive_ref"

cp packaging/fedora/one-time-passwords.spec "$topdir/SPECS/"

rpmbuild -ba "$@" \
    --define "_topdir $topdir" \
    "$topdir/SPECS/one-time-passwords.spec"

find "$topdir/RPMS" "$topdir/SRPMS" -name '*.rpm' -print
