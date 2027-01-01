Name:           windterm
Version:        %{?windterm_version}%{!?windterm_version:0.1.0}
Release:        1%{?dist}
Summary:        Cross-platform terminal workbench
License:        LicenseRef-Unknown
URL:            https://github.com/jiongjiongJOJO/WindTermRust
Source0:        windterm
Source1:        windterm.desktop
Source2:        windterm.svg
Requires:       glibc, libX11, libXcursor, libXi, libXrandr, libxkbcommon, libxkbcommon-x11, libwayland-client, libglvnd-egl, libglvnd-glx
Recommends:     openssh-clients

%description
WindTermRust is a terminal client and session workbench implemented in Rust.
It supports local shells and SSH, SFTP, Telnet, TCP, and serial sessions.

%prep

%build

%install
install -D -m 0755 %{SOURCE0} %{buildroot}%{_bindir}/windterm
install -D -m 0644 %{SOURCE1} %{buildroot}%{_datadir}/applications/io.github.windterm.WindTermRust.desktop
install -D -m 0644 %{SOURCE2} %{buildroot}%{_datadir}/icons/hicolor/scalable/apps/io.github.windterm.WindTermRust.svg

%files
%{_bindir}/windterm
%{_datadir}/applications/io.github.windterm.WindTermRust.desktop
%{_datadir}/icons/hicolor/scalable/apps/io.github.windterm.WindTermRust.svg

%changelog
* Fri Jan 01 2027 WindTermRust maintainers - 0.1.0-1
- Initial multi-architecture package.
