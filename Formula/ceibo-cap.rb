class CeiboCap < Formula
  desc "One-click screen recorder for the tray (Linux, X11)"
  homepage "https://github.com/fcireza/ceibo-cap"
  url "https://github.com/fcireza/ceibo-cap/releases/download/v0.9.26/ceibo-0.9.26-linux-x86_64.tar.gz"
  sha256 "1d15e5f04deeb67890a46fb977bd4de840f62fd4efcfd6992d1fa2cbbaa0363b"
  license all_of: ["MIT", "GPL-2.0-or-later"]

  livecheck do
    url :stable
    strategy :github_latest
  end

  depends_on arch: :x86_64
  depends_on :linux

  resource "gnome-extension" do
    url "https://github.com/fcireza/ceibo-cap/releases/download/v0.9.26/ceibo-0.9.26-gnome-extension.zip"
    sha256 "392b9700da4a8c3da86dd59a3dffc47e082b896079a070099ffb93b38d0a9e1d"
  end

  def install
    # The real binary lives in libexec; bin/ceibo-app is a small sh wrapper that reports missing host libraries
    # (with the package to install) instead of the raw loader error, then execs the binary unchanged.
    libexec.install "ceibo-app"
    bin.install "ceibo-gnome-extension"
    (bin/"ceibo-app").write <<~SH
      #!/bin/sh
      # BEGIN ceibo-app wrapper
      # Finds the real binary in ../libexec (following the Homebrew symlink), checks its shared libraries with
      # ldd when available, and execs it with the same arguments (no extra process).
      self="$0"
      while [ -L "$self" ]; do
        target="$(readlink "$self")"
        case "$target" in /*) self="$target" ;; *) self="$(dirname "$self")/$target" ;; esac
      done
      real="$(cd "$(dirname "$self")/../libexec" && pwd)/ceibo-app"
      if command -v ldd >/dev/null 2>&1; then
        missing="$(ldd "$real" 2>/dev/null | awk '/=> not found/ { print $1 }')"
        if [ -n "$missing" ]; then
          ids="$(. "${CEIBO_OS_RELEASE:-/etc/os-release}" 2>/dev/null; echo "${ID:-} ${ID_LIKE:-}")"
          fam=""
          for id in $ids; do
            case "$id" in
              debian|ubuntu) fam=apt; break ;;
              fedora|rhel|centos) fam=dnf; break ;;
              arch) fam=pacman; break ;;
            esac
          done
          apt="" dnf="" pac="" other=""
          # add <apt> <dnf> <pacman>: appends each package once, keeping order.
          add() {
            case "$apt " in *" $1 "*) ;; *) apt="$apt $1" ;; esac
            case "$dnf " in *" $2 "*) ;; *) dnf="$dnf $2" ;; esac
            case "$pac " in *" $3 "*) ;; *) pac="$pac $3" ;; esac
          }
          for lib in $missing; do
            case "$lib" in
              libwebkit2gtk-4.1*|libjavascriptcoregtk-4.1*) add libwebkit2gtk-4.1-0 webkit2gtk4.1 webkit2gtk-4.1 ;;
              libayatana-appindicator3*) add libayatana-appindicator3-1 libayatana-appindicator-gtk3 libayatana-appindicator ;;
              libxdo*) add libxdo3 libxdo xdotool ;;
              *) other="$other $lib" ;;
            esac
          done
          {
            echo "ceibo-app: missing shared libraries:"
            for lib in $missing; do echo "  $lib"; done
            if [ -n "$apt" ]; then
              echo "Install them with your distribution's package manager:"
              case "$fam" in apt|"") echo "  Debian/Ubuntu: sudo apt install$apt" ;; esac
              case "$fam" in dnf|"") echo "  Fedora: sudo dnf install$dnf" ;; esac
              case "$fam" in pacman|"") echo "  Arch: sudo pacman -S$pac" ;; esac
            fi
            [ -z "$other" ] || echo "No known package for:$other (search your package manager for it)."
            echo "Also needed (not checked here): the tray indicator library (loaded at runtime), ffmpeg and xprop/xwininfo"
            case "$fam" in apt|"") echo "  Debian/Ubuntu: sudo apt install libayatana-appindicator3-1 ffmpeg x11-utils" ;; esac
            case "$fam" in dnf|"") echo "  Fedora: sudo dnf install libayatana-appindicator-gtk3 ffmpeg-free xprop xwininfo (for H.264 use the ffmpeg of RPM Fusion: Fedora's ffmpeg-free has no x264 encoder)" ;; esac
            case "$fam" in pacman|"") echo "  Arch: sudo pacman -S libayatana-appindicator ffmpeg xorg-xprop xorg-xwininfo" ;; esac
          } >&2
          exit 127
        fi
      fi
      exec "$real" "$@"
      # END ceibo-app wrapper
    SH
    chmod 0755, bin/"ceibo-app"
    pkgshare.install "README.txt"
    ext = resource("gnome-extension")
    ext.fetch
    # The helper hands the original zip to `gnome-extensions install`; the extracted files are for reference.
    cp ext.cached_download, pkgshare/"ceibo-gnome-extension.zip"
    (pkgshare/"gnome-extension").install ext
  end

  def caveats
    <<~EOS
      Ceibo Cap needs these host libraries (install them with your distribution's package manager):
        webkit2gtk-4.1, ayatana-appindicator, ffmpeg, and x11-utils (xprop, xwininfo: window list).
      It records on X11 only: on Wayland it captures nothing and says so.
      If a linked library (such as webkit2gtk-4.1) is missing, ceibo-app names it and the package to install
      instead of starting. The tray indicator library (loaded at runtime), ffmpeg and x11-utils are not checked.

      GNOME extension: Homebrew does not touch your home directory. To install or update it, run as your user:
        ceibo-gnome-extension
      Then log out and back in (Wayland) or restart GNOME Shell with Alt+F2, r (X11).
    EOS
  end

  test do
    ENV["HOME"] = testpath
    ENV["CEIBO_SETTINGS_PATH"] = (testpath/"settings.json").to_s
    system bin/"ceibo-app", "settings"
    assert_path_exists pkgshare/"ceibo-gnome-extension.zip"
  end
end
