//! The closed lists of the binder (R-120): each reader tolerates a value it does not know and keeps it as read.

/// Defines an enum of the known names of one closed list, and a variant `Unknown` that holds any other name unchanged.
macro_rules! closed_list {
    ($(#[$meta:meta])* $name:ident { $($variant:ident => $text:literal),+ $(,)? }) => {
        $(#[$meta])*
        #[allow(missing_docs)]
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub enum $name {
            $($variant,)+
            /// A name that this binder does not know, kept as it was read.
            Unknown(String),
        }

        impl $name {
            /// The value of a written name; a name that is not known becomes `Unknown` and is never refused.
            #[must_use]
            pub fn parse(text: &str) -> Self {
                match text {
                    $($text => Self::$variant,)+
                    other => Self::Unknown(other.to_string()),
                }
            }

            /// The written name.
            #[must_use]
            pub fn as_str(&self) -> &str {
                match self {
                    $(Self::$variant => $text,)+
                    Self::Unknown(text) => text,
                }
            }

            /// Whether this binder knows the value.
            #[must_use]
            pub fn is_known(&self) -> bool {
                !matches!(self, Self::Unknown(_))
            }
        }
    };
}

closed_list! {
    /// The hole reasons, in the fixed order of the Term `hole-reason`.
    HoleReason {
        NoFile => "no-file",
        Unaccepted => "unaccepted",
        Stub => "stub",
        StaleScenario => "stale-scenario",
        StaleRequirement => "stale-requirement",
        JudgeChanged => "judge-changed",
        HarnessChanged => "harness-changed",
        Failing => "failing",
        Skipped => "skipped",
        NotRun => "not-run",
        Undecided => "undecided",
        Unproven => "unproven",
    }
}

closed_list! {
    /// The skip reasons of the Term `skip-reason`.
    SkipReason {
        RunnerSkip => "runner-skip",
        Ignored => "ignored",
        Disabled => "disabled",
        Filtered => "filtered",
        ExpectedToFail => "expected-to-fail",
    }
}

closed_list! {
    /// The red kinds of the Term `red-kind`.
    RedKind {
        Tdd => "tdd",
        Demo => "demo",
        Mutant => "mutant",
        None => "none",
    }
}

closed_list! {
    /// The five evidence kinds (R-156). The written names use underscores.
    EvidenceKind {
        Authority => "authority",
        DeclaredLink => "declared_link",
        ExecutedExamples => "executed_examples",
        BoundedCheck => "bounded_check",
        Proof => "proof",
    }
}

closed_list! {
    /// The five entry kinds of an evidence log.
    EventKind {
        Check => "check",
        Adoption => "adoption",
        Link => "link",
        TestResult => "test_result",
        Waiver => "waiver",
    }
}

closed_list! {
    /// The outcome of one test in a run record.
    TestResult {
        Pass => "pass",
        Fail => "fail",
        Skip => "skip",
    }
}

closed_list! {
    /// The failure kinds of the Term `failure-kind`.
    FailureKind {
        Assert => "assert",
        Other => "other",
    }
}
