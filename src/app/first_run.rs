//! The first launch on a computer with no Rex server yet: a calm setup view instead of the
//! connection failure the default local host would otherwise show (AppImageHub #13738).
//!
//! It shows only while nothing has been chosen: the one host a new install starts with
//! (`Settings::only_builtin_local_host`), not yet connected, opened without `--endpoint`,
//! `REX_SERVER`, a session option or a `rex://session` link. It ends for this window, never to
//! come back, once the person asks to connect (Use this computer, or any Retry), the host
//! connects for the first time, or the host list changes. After that a failure shows as it
//! always did. Nothing here starts, probes or configures a server: the host's worker keeps
//! trying as it always does, so a Rex started later is found on its own.
use super::{
    panel::Intent,
    theme::*,
    widgets::{Pill, app_logo, pill},
    workspace::Workspace,
};
use rex_rune::platform::local::LOCAL_SOCKET;
use rune::{El, Tx, col, row, text};

pub const TITLE: &str = "Connect to a Rex server";
pub const BODY: &str = if LOCAL_SOCKET {
    "Rex Rune shows terminals from a Rex server. Add a server you already use, or start Rex on this computer and Rex Rune will connect to it."
} else {
    "Enter the SSH or HTTPS address of an existing Rex server, or find one on your Tailscale network."
};
pub const ADD_HOST: &str = if LOCAL_SOCKET {
    "Add host…"
} else {
    "Find hosts…"
};
pub const DIRECT: &str = if LOCAL_SOCKET {
    "Use this computer"
} else {
    "Enter endpoint…"
};
pub const DIRECT_KEY: &str = if LOCAL_SOCKET {
    "first-run-use-this-computer"
} else {
    "first-run-enter-endpoint"
};
pub const FOOTER: &str = if LOCAL_SOCKET {
    "Rex Rune connects on its own when Rex starts on this computer."
} else {
    "For an OpenSSH alias like devbox, enter ssh://devbox."
};

fn connection_buttons() -> El {
    let discover = pill(
        "first-run-add-host",
        ADD_HOST,
        if LOCAL_SOCKET {
            Pill::Primary
        } else {
            Pill::Neutral
        },
        32.,
        |s: &mut Workspace, tx: &mut Tx| s.perform(Intent::AddHost, tx),
    )
    .preserve_focus_on_press(true);
    let direct = pill(
        DIRECT_KEY,
        DIRECT,
        if LOCAL_SOCKET {
            Pill::Neutral
        } else {
            Pill::Primary
        },
        32.,
        |s: &mut Workspace, tx: &mut Tx| {
            if LOCAL_SOCKET {
                s.perform(Intent::Retry, tx);
                tx.blur();
            } else {
                s.perform(Intent::AddHostManually, tx);
            }
        },
    )
    .preserve_focus_on_press(true);
    let buttons = row().gap(8.).center();
    if LOCAL_SOCKET {
        buttons.child(discover).child(direct)
    } else {
        buttons.child(direct).child(discover)
    }
}

/// Whether this window may still show the setup view, decided once at launch.
#[derive(Debug, Default)]
pub struct FirstRun {
    eligible: bool,
    ended: bool,
}

impl FirstRun {
    pub fn new(eligible: bool) -> Self {
        Self {
            eligible,
            ended: false,
        }
    }
}

impl Workspace {
    /// The setup view is on screen in place of the connection failure. An Add host or Edit
    /// host form over it leaves it calm: only a saved change to the host list ends it.
    pub fn first_run(&self) -> bool {
        self.first_run.eligible
            && !self.first_run.ended
            && self.settings.only_builtin_local_host()
            && self.active == 0
            && !self.model().connected
    }

    /// Ends the setup view for this window: failures show as they always did from now on.
    pub(super) fn end_first_run(&mut self) {
        self.first_run.ended = true;
    }

    /// The setup view itself: what Rex Rune needs and the two ways to give it, with no word
    /// of anything having gone wrong.
    pub(super) fn first_run_view(&self) -> El {
        col().key("empty").w_full().h_full().center().child(
            col()
                .key("first-run")
                .w_frac(0.94)
                .max_w(420.)
                .px(12.)
                .gap(12.)
                .items_center()
                .child(app_logo(self, 44.))
                .child(
                    text(TITLE)
                        .key("empty-title")
                        .font(strong(17.))
                        .color(rgb(ink()))
                        .wrap()
                        .max_w(360.)
                        .align(rune::Align::Center),
                )
                .child(
                    text(BODY)
                        .key("first-run-body")
                        .font(ui(13.))
                        .color(rgb(muted()))
                        .wrap()
                        .max_w(360.)
                        .align(rune::Align::Center),
                )
                .child(rune::el().h(4.))
                .child(connection_buttons())
                .child(
                    text(FOOTER)
                        .key("first-run-footer")
                        .font(ui(11.))
                        .color(rgb(muted()))
                        .wrap()
                        .max_w(360.)
                        .align(rune::Align::Center),
                ),
        )
    }
}
