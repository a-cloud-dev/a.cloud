# Synthetic FigCraft import fixture

The Northstar sign-in frame, greeting, vector and button instance are handcrafted test data, not extracted from any Figma account or customer file.

`northstar.fig` was produced with the FigCraft CLI 0.21.0:

```sh
figcraft-cli convert northstar-rest.json /tmp/northstar.figcraft
figcraft-cli convert --strict /tmp/northstar.figcraft northstar.fig
```

This checks import handling for a known-compatible file. It does not imply parity with all Figma capabilities or files.

## Genuine Figma export

Feather.Icons.v4.29.0.fig is the unmodified official
[Feather Icons for Figma v4.29.0 release asset](https://github.com/kevintoepfer/figma-feather/releases/tag/v4.29.0).
The project [expressly licenses the Figma library under MIT](https://github.com/kevintoepfer/figma-feather#license).
The original Feather artwork is MIT-licensed by Cole Bemis. Both notices are
retained here. The file is a legacy raw fig-kiwi Figma export, not generated
by FigCraft. SHA-256:
8838534b9775e41b8be1dddb279994ec85fb3d932e8b1e77ddf7672906921718.
