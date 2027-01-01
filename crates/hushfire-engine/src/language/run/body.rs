//! Finding a step inside an ability's body, to carry on from it.

use crate::language::ast::{Step, Until};

/// The step at a position in a body.
pub(crate) fn step_at<'a>(body: &'a [Step], site: &[u32]) -> Option<&'a Step> {
    let (first, rest) = site.split_first()?;
    let step = body.get(usize::try_from(*first).ok()?)?;
    if rest.is_empty() {
        return Some(step);
    }
    match step {
        Step::If {
            then, otherwise, ..
        } => {
            let (branch, rest) = rest.split_first()?;
            step_at(if *branch == 0 { then } else { otherwise }, rest)
        }
        Step::Each { body, .. } => step_at(body, rest.get(1..)?),
        Step::After { body, .. } => step_at(body, rest),
        _ => None,
    }
}

/// The body of the `after` step at a position.
pub(super) fn after_body<'a>(body: &'a [Step], site: &[u32]) -> Option<&'a [Step]> {
    match step_at(body, site)? {
        Step::After { body, .. } => Some(body),
        _ => None,
    }
}

pub(super) fn step_until(step: &Step) -> Option<&Until> {
    match step {
        Step::Mark { until, .. }
        | Step::Grant { until, .. }
        | Step::Reveal { until, .. }
        | Step::Present { until, .. }
        | Step::Channel { until, .. } => Some(until),
        _ => None,
    }
}
