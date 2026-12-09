use crate::{
    drift::DriftLog,
    execution::ExecutionError,
    known_outage::{KnownOutage, Standing},
    outage_notice::OutageNotice,
    run_stage::RunStage,
};
use derive_more::Display;
use jiff::civil::Date;

/// What a run amounts to once the outage its example declares, if any, is taken into account.
#[derive(Debug)]
pub enum Verdict<'declared> {
    /// The run passed. A declaration it did not need is noticed, so the block can go.
    Passed {
        /// Whatever a live source drifted to.
        drift: DriftLog,

        /// A declaration the run no longer needs.
        leftover: Option<OutageNotice<'declared>>,
    },

    /// The run failed where a declaration that still holds says it would, so it passes.
    Excused(OutageNotice<'declared>),

    /// The run failed, and its example declares no outage.
    Failed(ExecutionError),

    /// The run failed, and the outage its example declares does not cover the failure.
    Uncovered {
        /// What the run failed with.
        failure: ExecutionError,

        /// Why the declaration does not cover it.
        gap: Gap,
    },
}

/// Why a declared outage does not cover a run's failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Display)]
pub enum Gap {
    /// The run failed at another stage than the one declared, or outside the stages altogether.
    #[display("a known outage is declared at the {declared} stage until {until}, and does not cover a failure anywhere else")]
    AnotherStage {
        /// The stage the outage is declared at.
        declared: RunStage,

        /// The declared last day.
        until: Date,
    },

    /// The declaration's last day has passed.
    #[display("the outage declared until {until} has expired, so the failure counts")]
    Expired {
        /// The declared last day.
        until: Date,
    },
}

/// Weighs a run's outcome against the outage its example declares, on `today` in UTC.
///
/// Takes the day rather than reading the clock, so every outcome can be checked for any day.
pub fn judge(outcome: Result<DriftLog, ExecutionError>, declared: Option<&KnownOutage>, today: Date) -> Verdict<'_> {
    match (outcome, declared) {
        (Ok(drift), None) => Verdict::Passed { drift, leftover: None },
        (Err(failure), None) => Verdict::Failed(failure),
        (Ok(drift), Some(declared)) => Verdict::Passed {
            drift,
            leftover: Some(match declared.standing(today) {
                Standing::Held => OutageNotice::Over { declared },
                Standing::Expired => OutageNotice::Expired { declared },
            }),
        },
        (Err(failure), Some(declared)) => match declared.standing(today) {
            Standing::Expired => Verdict::Uncovered {
                failure,
                gap: Gap::Expired { until: declared.until },
            },
            Standing::Held if failure.stage() == Some(declared.fails_at) => Verdict::Excused(OutageNotice::Held {
                declared,
                failure: failure.to_string(),
            }),
            Standing::Held => Verdict::Uncovered {
                failure,
                gap: Gap::AnotherStage {
                    declared: declared.fails_at,
                    until: declared.until,
                },
            },
        },
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        assertion_target::AssertionTarget,
        dataset::DatasetError,
        drift::DriftLog,
        execution::ExecutionError,
        known_outage::KnownOutage,
        outage_notice::OutageNotice,
        program_name::ProgramName,
        run_stage::RunStage,
        verdict::{Gap, Verdict, judge},
        verification::VerificationError,
    };
    use jiff::civil::{Date, date};
    use std::{io, path::PathBuf};

    /// The declared last day.
    const UNTIL: Date = date(2027, 1, 31);

    /// The day after it.
    const AFTER: Date = date(2027, 2, 1);

    fn declared(stage: &str) -> Option<KnownOutage> {
        toml::from_str(&format!("reason = \"the server is down\"\nfails-at = \"{stage}\"\nuntil = \"2027-01-31\"\n")).ok()
    }

    fn run_failure() -> ExecutionError {
        ExecutionError::RunFailed {
            program: ProgramName::Docker,
            code: Some(1),
        }
    }

    fn verification_failure() -> ExecutionError {
        ExecutionError::Verification(VerificationError::TooFewEntities {
            target: AssertionTarget::File(PathBuf::from("out/WaterObserved.jsonld")),
            fewest: 110,
            found: 3,
        })
    }

    #[test]
    fn a_pass_without_a_declaration_passes_with_its_drift() {
        assert!(matches!(judge(Ok(DriftLog::default()), None, UNTIL), Verdict::Passed { leftover: None, .. }));
    }

    #[test]
    fn a_failure_without_a_declaration_fails() {
        assert!(matches!(
            judge(Err(run_failure()), None, UNTIL),
            Verdict::Failed(ExecutionError::RunFailed { .. })
        ));
    }

    #[test]
    fn a_failure_at_the_declared_stage_on_the_last_day_is_excused() {
        let declared = declared("run");
        let verdict = declared.as_ref().map(|declared| judge(Err(run_failure()), Some(declared), UNTIL));

        assert!(verdict.is_some_and(|verdict| matches!(verdict, Verdict::Excused(OutageNotice::Held { failure, .. }) if failure == "docker exited with 1")));
    }

    #[test]
    fn a_failure_at_another_stage_while_the_declaration_holds_still_fails() {
        let declared = declared("run");
        let verdict = declared.as_ref().map(|declared| judge(Err(verification_failure()), Some(declared), UNTIL));

        assert!(verdict.is_some_and(|verdict| matches!(
            verdict,
            Verdict::Uncovered {
                failure: ExecutionError::Verification(_),
                gap: Gap::AnotherStage {
                    declared: RunStage::Run,
                    until: UNTIL
                }
            }
        )));
    }

    #[test]
    fn a_failure_outside_the_stages_while_the_declaration_holds_still_fails() {
        let declared = declared("fetch");
        let failure = ExecutionError::Dataset(DatasetError::NoShell {
            source: io::Error::other("no shell"),
        });
        let verdict = declared.as_ref().map(|declared| judge(Err(failure), Some(declared), UNTIL));

        assert!(verdict.is_some_and(|verdict| matches!(
            verdict,
            Verdict::Uncovered {
                gap: Gap::AnotherStage { declared: RunStage::Fetch, .. },
                ..
            }
        )));
    }

    #[test]
    fn a_pass_while_the_declaration_holds_says_the_outage_is_over() {
        let declared = declared("verify");
        let verdict = declared.as_ref().map(|declared| judge(Ok(DriftLog::default()), Some(declared), UNTIL));

        assert!(verdict.is_some_and(|verdict| matches!(
            verdict,
            Verdict::Passed {
                leftover: Some(OutageNotice::Over { .. }),
                ..
            }
        )));
    }

    #[test]
    fn a_failure_at_the_declared_stage_the_day_after_the_last_day_fails() {
        let declared = declared("run");
        let verdict = declared.as_ref().map(|declared| judge(Err(run_failure()), Some(declared), AFTER));

        assert!(verdict.is_some_and(|verdict| matches!(
            verdict,
            Verdict::Uncovered {
                gap: Gap::Expired { until: UNTIL },
                ..
            }
        )));
    }

    #[test]
    fn a_failure_at_another_stage_the_day_after_the_last_day_fails_as_expired() {
        let declared = declared("run");
        let verdict = declared.as_ref().map(|declared| judge(Err(verification_failure()), Some(declared), AFTER));

        assert!(verdict.is_some_and(|verdict| matches!(verdict, Verdict::Uncovered { gap: Gap::Expired { .. }, .. })));
    }

    #[test]
    fn a_pass_the_day_after_the_last_day_says_the_expired_block_can_go() {
        let declared = declared("run");
        let verdict = declared.as_ref().map(|declared| judge(Ok(DriftLog::default()), Some(declared), AFTER));

        assert!(verdict.is_some_and(|verdict| matches!(
            verdict,
            Verdict::Passed {
                leftover: Some(OutageNotice::Expired { .. }),
                ..
            }
        )));
    }

    #[test]
    fn a_gap_names_the_declared_stage_and_last_day() {
        let gap = Gap::AnotherStage {
            declared: RunStage::Run,
            until: UNTIL,
        };

        assert_eq!(
            gap.to_string(),
            "a known outage is declared at the run stage until 2027-01-31, and does not cover a failure anywhere else"
        );
    }
}
