%global debug_package %{nil}
Name: vocaltype
Version: 0.1.0
Release: 0.4.beta4%{?dist}
Summary: Offline speech dictation for KDE Plasma (experimental)
License: MIT AND Apache-2.0
URL: https://github.com/ktamulonis/VocalType
ExclusiveArch: x86_64
Requires: /usr/bin/curl
Requires: /usr/bin/sha256sum
Requires: libappindicator-gtk3
Requires: xdg-desktop-portal
Requires: pipewire-alsa
Recommends: xdg-desktop-portal-kde
%description
Local dictation with CPU inference, explicit model setup, and experimental
Wayland shortcuts and AT-SPI insertion. No model weights are included.

%install
cd "%{source_root}"
install -Dm755 target/vocal-type %{buildroot}%{_bindir}/vocal-type
for variant in generic avx2; do
  install -Dm755 target/vocal-type-$variant %{buildroot}%{_libexecdir}/vocaltype/vocal-type-$variant
done
install -Dm755 target/native/vocal-clean %{buildroot}%{_libexecdir}/vocaltype/vocal-clean
install -Dm755 packaging/fedora/vocaltype-codex %{buildroot}%{_bindir}/vocaltype-codex
install -Dm755 packaging/fedora/codex-editor %{buildroot}%{_libexecdir}/vocaltype/codex-editor
install -Dm755 packaging/fedora/vocal %{buildroot}%{_bindir}/vocal
install -Dm755 packaging/fedora/vocaltype-model %{buildroot}%{_bindir}/vocal
%{_bindir}/vocaltype-model
install -Dm644 models/cleanup.tsv %{buildroot}%{_datadir}/vocaltype/cleanup.tsv
install -Dm644 packaging/fedora/com.ktamulonis.vocaltype.desktop %{buildroot}%{_datadir}/applications/com.ktamulonis.vocaltype.desktop
install -Dm644 src-tauri/icons/icon.png %{buildroot}%{_datadir}/icons/hicolor/512x512/apps/com.ktamulonis.vocaltype.png
install -Dm644 LICENSE %{buildroot}%{_datadir}/licenses/vocaltype/LICENSE
install -Dm644 THIRD_PARTY_NOTICES.md %{buildroot}%{_datadir}/licenses/vocaltype/THIRD_PARTY_NOTICES.md
install -Dm644 target/llama.cpp-1.2.0/LICENSE %{buildroot}%{_datadir}/licenses/vocaltype/LICENSE.llama
install -Dm644 packaging/fedora/LICENSE.whisper %{buildroot}%{_datadir}/licenses/vocaltype/LICENSE.whisper

%files
%{_bindir}/vocal-type
%{_bindir}/vocal
%{_bindir}/vocaltype-model
%{_bindir}/vocaltype-codex
%{_libexecdir}/vocaltype
%{_datadir}/vocaltype
%{_datadir}/applications/com.ktamulonis.vocaltype.desktop
%{_datadir}/icons/hicolor/512x512/apps/com.ktamulonis.vocaltype.png
%license %{_datadir}/licenses/vocaltype
