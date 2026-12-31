# Quick start

## Choose an edition

Miyu comes in the two editions below; choose by how you like to work:

- Desktop edition `miyu-agent-desktop`
  
  Provides the system tray and the web interface; after installing it you can open it straight from your application menu. To keep packaging simple, the desktop edition on Windows and macOS also includes the terminal interface (`tui`).

- Terminal edition `miyu-agent`
  
  Provides the terminal interface; install this edition if you use Miyu in a terminal.

  >> It is best to have two agents: when one breaks, there is still the other. If you do not need extensions such as connecting to IM apps, I would recommend [`litemiyu`](https://github.com/miyu-agent/litemiyu) instead.

## Install

The way to install differs by operating system, so mind which one you use. Where there are several ways, any one of them is enough.

>Every package mentioned below can be downloaded from `Assets` on the [releases page](https://github.com/miyu-agent/miyu/releases). For more detailed installation docs, see [Installing, upgrading and uninstalling](install.md).


<details><summary><h3>[Expand/collapse] Install the desktop edition</h3></summary>

#### Windows users

Download the `.msi` installer from the [releases page](https://github.com/miyu-agent/miyu/releases) and double-click it.

> The installer is not signed. If "Windows protected your PC" appears while installing, click "More info" and then "Run anyway".

#### MacOS users

- Download the `.dmg` from the [releases page](https://github.com/miyu-agent/miyu/releases), open it and drag `Miyu` into the Applications folder

- Homebrew

  ```
  brew install --cask miyu-agent/tap/miyu-agent-desktop
  ```

> The app is not signed. The first time you open Miyu, macOS says it cannot verify the developer. Open "System Settings → Privacy & Security", find the entry for `Miyu` near the bottom, and click "Open Anyway". You can also allow it by running this command in a terminal:
>
> ```sh
> xattr -dr com.apple.quarantine /Applications/Miyu.app
> ```
>
> You only need to do this once; after that it opens normally.

#### Arch Linux users

- AUR
  
    ```
    paru -S miyu-agent-desktop
    ```

#### Other Linux users

- Download from the [releases page](https://github.com/miyu-agent/miyu/releases)

  Download the package for your distribution.

</details>

<details><summary><h3>[Expand/collapse] Install the terminal edition</h3></summary>

#### Windows users

- Install script
  
    Run this command in PowerShell (Windows Terminal opens it by default; it does not work in Command Prompt, `cmd`):

    ```powershell
    & ([scriptblock]::Create((irm https://shorin.xyz/miyusetupforwindows)))
    ```

#### MacOS users

- Homebrew 

    ```sh
    brew install miyu-agent/tap/miyu-agent
    ```

- Install script

    ```sh
    curl -fsSL https://shorin.xyz/miyusetup | sh
    ```

#### Arch Linux users

- AUR
  
    ```
    paru -S miyu-agent
    ```

#### Other Linux users

- Install script

  ```
  curl -fsSL https://shorin.xyz/miyusetup | sh
  ```

</details>

## First launch

After you install the desktop edition, Miyu appears in your application menu. Once it is started you see the Miyu icon in the system tray; right-click the icon for the menu and choose `Open Web Interface` to open `webui`. If you installed the terminal edition, run `miyu` or `miyu tui` in a terminal to use the TUI. The desktop edition on Windows and macOS includes the TUI too; on macOS, first choose `Install Command Line Tool…` in the tray menu, and after that you can run `miyu` in a terminal. If the web interface is installed, you can also open `webui` without the tray by running `miyu web` in a terminal.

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

