%global debug_package %{nil}

Name:           one-time-passwords
Version:        2.0.0
Release:        1%{?dist}
Summary:        Minimal TOTP authenticator for GNOME

License:        MIT
URL:            https://github.com/Nebugodanesser/OneTimePasswords
Source0:        %{url}/archive/refs/tags/v%{version}/OneTimePasswords-%{version}.tar.gz

BuildRequires:  gcc
BuildRequires:  cargo
BuildRequires:  rust >= 1.85
BuildRequires:  pkgconfig(gtk4) >= 4.6
BuildRequires:  pkgconfig(libadwaita-1) >= 1.1

Requires:       gtk4 >= 4.6
Requires:       libadwaita >= 1.1

%description
OneTimePasswords is a minimal two-factor authenticator for GNOME. It generates
RFC 6238 TOTP codes with SHA-1, six digits and a 30-second period, refreshes
them automatically, and stores accounts locally in the user's home directory.
The interface supports English, Russian, Simplified Chinese, Spanish, French
and German, as well as light, dark and system themes. Accounts can be
imported from QR codes, including Google Authenticator exports.

%prep
%autosetup -n OneTimePasswords-%{version}

%build
cargo build --release --locked

%check
cargo test --release --locked

%install
%make_install PREFIX=%{_prefix}
strip --strip-all %{buildroot}%{_bindir}/one-time-passwords
rm -f %{buildroot}%{_datadir}/applications/mimeinfo.cache
rm -f %{buildroot}%{_datadir}/icons/hicolor/icon-theme.cache

%files
%license LICENSE
%doc README.md
%{_bindir}/one-time-passwords
%{_datadir}/applications/io.github.nebugodanesser.OneTimePasswords.desktop
%{_datadir}/metainfo/io.github.nebugodanesser.OneTimePasswords.metainfo.xml
%{_datadir}/icons/hicolor/scalable/apps/io.github.nebugodanesser.OneTimePasswords.svg
%{_datadir}/one-time-passwords/locales/*.toml

%changelog
* Wed Dec 16 2026 Nebugodanesser <nebugodanesser@users.noreply.github.com> - 2.0.0-1
- Add QR code import with Google Authenticator export support
- Remove JSON export/import and fix reopening dialogs

* Thu Dec 10 2026 Nebugodanesser <nebugodanesser@users.noreply.github.com> - 1.0.0-1
- Initial RPM package for Fedora 45
