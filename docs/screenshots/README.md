# README gallery

Captured on 2026-12-05 from the native GUI (`crates/freergb-gui`) at
1600 × 1000, dark theme, English (`lighting-de.png`: German), against a real
`freergbd --no-hardware --virtual-device --no-modules`. No physical device,
native driver or sensor reading was used. The `cooling-setup-*.jpg` images are
older captures of the retired web GUI's setup wizard.

## Refresh

```bash
cargo build -p freergb-daemon -p freergb-gui
LANGX=en xvfb-run -s "-screen 0 1600x1000x24 +extension GLX" bash scripts/capture-native-screenshots.sh
cp /tmp/caps/*.png docs/screenshots/
```
