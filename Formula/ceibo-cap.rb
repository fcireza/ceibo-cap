class CeiboCap < Formula
  desc "One-click screen recorder for the tray (Linux, X11)"
  homepage "https://github.com/fcireza/ceibo-cap"
  url "https://github.com/fcireza/ceibo-cap/releases/download/v0.9.16/ceibo-0.9.16-linux-x86_64.tar.gz"
  sha256 "22a7e1f9d332bdac94360ac4617cdbba5248be62760738c8756460a4f679b814"
  license all_of: ["MIT", "GPL-2.0-or-later"]

  livecheck do
    url :stable
    strategy :github_latest
  end

  depends_on arch: :x86_64
  depends_on :linux

  resource "gnome-extension" do
    url "https://github.com/fcireza/ceibo-cap/releases/download/v0.9.16/ceibo-0.9.16-gnome-extension.zip"
    sha256 "d8dd188428f78f241aa22c2da2d90f7c475e92ed59e53898b7f9bb5d20b23f9b"
  end

  def install
    bin.install "ceibo-app", "ceibo-gnome-extension"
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
