# Quick start

## Quick install

Miyu comes in two editions; pick the one that fits how you work, one is enough:

- Desktop edition (`miyu-agent-desktop`): once installed you can open it from your application menu. It contains the core, the web interface (`webui`) and the system tray (`applet`). On Windows and macOS the desktop edition also includes the terminal interface (`tui`).
- Terminal edition (`miyu-agent`): used in a terminal. It contains the core and the terminal interface (`tui`).

> It is best to have two agents: when one breaks, there is still the other.

If you only use the TUI and want the most extreme lightweight design, I recommend [`litemiyu`](https://github.com/miyu-agent/litemiyu).

The way to install differs by operating system, so pick the one you use. The installers mentioned below are all on the [releases page](https://github.com/miyu-agent/miyu/releases); for the details of each way, upgrading and uninstalling, see [Installing, upgrading and uninstalling](install.md).

### Windows

Desktop edition: download the `.msi` installer and double-click it.

Terminal edition: run this in PowerShell:

```powershell
& ([scriptblock]::Create((irm https://shorin.xyz/miyusetupforwindows)))
```

### MacOS

Desktop edition: download the `.dmg`, or install it with Homebrew:

```sh
brew install --cask miyu-agent/tap/miyu-agent-desktop
```

Terminal edition: install it with Homebrew:

```sh
brew install miyu-agent/tap/miyu-agent
```

You can also use the install script:

```sh
curl -fsSL https://shorin.xyz/miyusetup | sh
```

### Linux

Desktop edition: download the `.deb`, `.rpm` or `.pkg.tar.zst` of `miyu-agent-desktop` and install it with your system's package manager.

Terminal edition: run:

```sh
curl -fsSL https://shorin.xyz/miyusetup | sh
```

### Arch Linux

You can also install from the AUR. Terminal edition:

```sh
paru -S miyu-agent
```

Desktop edition:

```sh
paru -S miyu-agent-desktop
```

### Optional: custom install

You can install only the core and then pick what to install with the `miyu pkg` command. To install only the core, add `--core` after the install script command:

```sh
curl -fsSL https://shorin.xyz/miyusetup | sh -s -- --core
```

On Windows, add `-Core`:

```powershell
& ([scriptblock]::Create((irm https://shorin.xyz/miyusetupforwindows))) -Core
```

For example, if you only want the web interface, run:

```sh
miyu pkg install webui
```

The package for the terminal interface is `tui`. Run `miyu pkg --help` to see how to use it.

## First launch

After you install the desktop edition, Miyu appears in your application menu. Once it is started you see the Miyu icon in the system tray; right-click the icon for the menu and choose `Open Web Interface` to open `webui`. If you installed the terminal edition, run `miyu` or `miyu tui` in a terminal to use the TUI. The desktop edition on Windows and macOS includes the TUI too; on macOS, first choose `Install Command Line Tool…` in the tray menu, and after that you can run `miyu` in a terminal. If you installed only the core and `webui`, run `miyu web` in a terminal to open `webui`.

The first launch starts the first-run guide. After you click `Start`, it goes through these steps:

### Interface language

Decides which language the interface is shown in. With the first option, `Follow system (auto)`, selected, some content is still shown in English for visual reasons.

### Select a model provider

Set up an AI provider and pick a model; custom providers are supported.

### Create persona

A "persona" is who the AI you talk to is, and it decides the AI's memory. Different sessions can use different personas.

Give your AI a `Name`, set an `Avatar`, and write a `Detailed prompt` that describes the AI in detail. To shape how the AI speaks, add a few pairs of `Example dialogue`; to keep the AI from drifting away from its persona in long conversations, use the `Reminder phrases` feature.

Of course, you can also skip this and use Miyu with `No persona`; memory still works as usual.

### How the AI knows you

Here you can describe yourself: set the `Reply language` you prefer and your `Name`, and use a prompt to describe yourself in detail or say what you want the AI to keep in mind.

Of course, you can skip this too.

### Select preset

A "preset" is which features are turned on. Miyu ships with some presets, and you can also create your own `Custom preset`. Each session can have its own preset, and you can switch presets in the middle of a session.

### Turn on the built-in semantic model?

The semantic model greatly improves retrieval, so memory and knowledge base searches get better results. Unless your machine is a twenty-year-old antique, turning it on is recommended.

### Open to the local network

> webui only

`webui` can be opened to the local network, so other devices on the same network can reach the machine Miyu runs on. Together with a virtual networking tool such as `tailscale` or `easytier`, you can reach `webui` when you are away as well.

### Seamless integration into the terminal

> tui only

You can choose to install the shellhook into shells such as `bash`, fish and zsh. Once installed, the terminal is the harness itself: you can type to talk directly and run harness commands directly, without affecting normal use of the shell.

## Packages

Once the guide is finished you can use the basic features for agent work. Most of the basic features come as built-in packages, and you can install extra packages to add to what Miyu can do.

### Installing and removing

In `webui`, click the gear icon at the bottom of the left sidebar to open the settings page and go to the `Get software` page; in `tui`, run `/config` in the input box and go to the `Packages` page of the settings menu; you can also use the `miyu pkg` command, see `miyu pkg --help` for how.

### Changing settings

An extension package's settings are mainly in two places. Go to the installed packages page, find the installed package and open its details page to see its settings. A package can also bring its own dashboard; besides opening it from the package's details page, the `Dashboards` page of the settings menu collects these dashboards for quick access.

### Making your own extension

If you want to create and publish your own package, you can read: [Writing a Miyu package](../dev/packages.md), or start from the [package template](https://github.com/miyu-agent/miyu-package-template).

## Connecting chat platforms

Miyu's official package source includes a ready-to-use IM integration.

Install the `Connect Messaging` (`miyu-im`) package and open its dashboard. Besides opening the dashboard from `tui` or `webui`, you can run `miyu im web`. On the home page, click `New connection` to see the supported platforms and ways to connect, then follow the guide step by step. After creating a connection, click the `New` button on the `Chat settings` page to create a chat card, where you set how the AI behaves in each group chat/private chat.

## Tips

### Model pools

Miyu has three built-in tiers of model pools, and you can also define your own. If you have suitable models, setting up the `Lite pool` and the `Flagship pool` is recommended: the `Lite pool` is used by default to name sessions, and the `Flagship pool` can serve the `advisor` feature, which lets the AI ask a flagship model for help.

### Autonomous loops

A prompt that starts with `/loop` puts the AI into an autonomous loop: the AI works through the task the user gave it on its own, at a suitable pace.

