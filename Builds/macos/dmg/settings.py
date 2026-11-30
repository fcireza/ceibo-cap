# dmgbuild settings: window size, background and icon positions (no Finder needed, works in CI).
# Run through Builds/macos/make-dmg.sh, which passes the paths in `defines`.
app = defines["app"]            # path to the .app to ship
background = defines["background"]

format = "UDZO"
files = [app]
symlinks = {"Applications": "/Applications"}
icon = None
window_rect = ((200, 200), (600, 400))
default_view = "icon-view"
show_status_bar = False
show_tab_view = False
show_toolbar = False
show_pathbar = False
show_sidebar = False
icon_size = 112
text_size = 13
icon_locations = {"Ceibo Cap.app": (150, 205), "Applications": (450, 205)}
