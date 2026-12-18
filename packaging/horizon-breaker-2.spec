# Packages a horizon-breaker-2 binary that was already built (see build-packages.sh).
Name:           horizon-breaker-2
Version:        %{pkg_version}
Release:        1%{?dist}
Summary:        Marble-shooting puzzle game: match three, stop the chain
License:        MIT AND OFL-1.1
URL:            https://github.com/techytj/horizon-breaker-2
BuildArch:      x86_64
Requires:       alsa-lib
Requires:       libglvnd-glx
Requires:       libX11
Requires:       libXi
Requires:       libxkbcommon
Requires:       systemd-libs

%description
Horizon Breaker 2 is a marble-shooting puzzle game. Fire marbles into a rolling
chain, match three or more of a colour to pop them, and stop the chain before
it falls into the black hole. Sixty tracks and six bosses across six regions of space, plus Endless, time trial, one-life and boss run modes.

%install
install -Dm755 %{stage}/horizon-breaker-2 %{buildroot}%{_bindir}/horizon-breaker-2
install -Dm644 %{stage}/horizon-breaker-2.desktop %{buildroot}%{_datadir}/applications/horizon-breaker-2.desktop
install -Dm644 %{stage}/horizon-breaker-2.png %{buildroot}%{_datadir}/icons/hicolor/256x256/apps/horizon-breaker-2.png
install -Dm644 %{stage}/README.md %{buildroot}%{_docdir}/horizon-breaker-2/README.md
install -Dm644 %{stage}/LICENSE %{buildroot}%{_datadir}/licenses/horizon-breaker-2/LICENSE
install -Dm644 %{stage}/FONT-LICENSE.txt %{buildroot}%{_datadir}/licenses/horizon-breaker-2/FONT-LICENSE.txt

%files
%{_bindir}/horizon-breaker-2
%{_datadir}/applications/horizon-breaker-2.desktop
%{_datadir}/icons/hicolor/256x256/apps/horizon-breaker-2.png
%doc %{_docdir}/horizon-breaker-2/README.md
%license %{_datadir}/licenses/horizon-breaker-2/LICENSE
%license %{_datadir}/licenses/horizon-breaker-2/FONT-LICENSE.txt
