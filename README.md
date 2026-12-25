statusbar
===========================

[<img alt="github" src="https://img.shields.io/badge/github-wcampbell0x2a/statusbar-8da0cb?style=for-the-badge&labelColor=555555&logo=github" height="20">](https://github.com/wcampbell0x2a/statusbar)
[<img alt="crates.io" src="https://img.shields.io/crates/v/statusbar.svg?style=for-the-badge&color=fc8d62&logo=rust" height="20">](https://crates.io/crates/statusbar)
[<img alt="docs.rs" src="https://img.shields.io/badge/docs.rs-statusbar-66c2a5?style=for-the-badge&labelColor=555555&logo=docs.rs" height="20">](https://docs.rs/statusbar)
[<img alt="build status" src="https://img.shields.io/github/actions/workflow/status/wcampbell0x2a/statusbar/main.yml?branch=master&style=for-the-badge" height="20">](https://github.com/wcampbell0x2a/statusbar/actions?query=branch%3Amaster)

A DWM statusbar that shows the following information:
```
[maki █ ░][hostname][user] => cpu %, mem %, net [ip0, ip1[ssid]], bat [bat0, bat1], pwr 0.0W [AC], date time
```

## install
`cargo install --locked statusbar` or see our github [releases](https://github.com/wcampbell0x2a/statusbar/releases).

## usage
```
Usage: statusbar [OPTIONS]

Options:
      --interface <INTERFACE>
          network interface for display of ip addresses
      --username <USERNAME>
          override return from first user in sys.users()
      --maki-status-dir <MAKI_STATUS_DIR>
          directory of the maki session states [default: $XDG_STATE_HOME/maki/statusbar]
  -h, --help
          Print help
  -V, --version
          Print version
```

For example:
```
./statusbar --interface wlan0 --interface enp0s31f6
```

## maki
The `[maki]` section shows one glyph for each live [maki](https://maki.sh)
session: `█` when the session works, and `░` when it is idle or waits for input.
The section is shown only when a session is live. It needs the
[maki-session-status](https://github.com/zipadoodlez/maki-session-status)
plugin, which writes the session states to `<pid>.status` files in
`--maki-status-dir`. The file of a process that exited is ignored. A file that
did not change for more than 10 s is also ignored, because the plugin writes
each file every 3 s.
