# Packages a horizon-breaker binary that was already built (see build-packages.sh).
Name:           horizon-breaker
Version:        %{pkg_version}
Release:        1%{?dist}
Summary:        Marble-shooting puzzle game: match three, stop the chain
License:        MIT AND OFL-1.1
URL:            https://github.com/techytj/horizon-breaker
BuildArch:      x86_64
# (its name until 1.0)
Obsoletes:      horizon-breaker-2 < 1.0.0
Requires:       alsa-lib
Requires:       libglvnd-glx
Requires:       libX11
Requires:       libXi
Requires:       libxkbcommon
Requires:       systemd-libs

%description
Horizon Breaker is a marble-shooting puzzle game. Fire marbles into a rolling
chain, match three or more of a colour to pop them, and stop the chain before
it falls into the black hole. Sixty tracks and six bosses across six regions of space, plus Endless, time trial, one-life and boss run modes.

%install
install -Dm755 %{stage}/horizon-breaker %{buildroot}%{_bindir}/horizon-breaker
install -Dm644 %{stage}/horizon-breaker.desktop %{buildroot}%{_datadir}/applications/horizon-breaker.desktop
install -Dm644 %{stage}/horizon-breaker.png %{buildroot}%{_datadir}/icons/hicolor/256x256/apps/horizon-breaker.png
install -Dm644 %{stage}/README.md %{buildroot}%{_docdir}/horizon-breaker/README.md
install -Dm644 %{stage}/LICENSE %{buildroot}%{_datadir}/licenses/horizon-breaker/LICENSE
install -Dm644 %{stage}/FONT-LICENSE.txt %{buildroot}%{_datadir}/licenses/horizon-breaker/FONT-LICENSE.txt

%files
%{_bindir}/horizon-breaker
%{_datadir}/applications/horizon-breaker.desktop
%{_datadir}/icons/hicolor/256x256/apps/horizon-breaker.png
%doc %{_docdir}/horizon-breaker/README.md
%license %{_datadir}/licenses/horizon-breaker/LICENSE
%license %{_datadir}/licenses/horizon-breaker/FONT-LICENSE.txt
