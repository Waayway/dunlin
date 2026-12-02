/// Which profile [`crate::Core::target_equalizer`]/[`crate::Core::set_target_equalizer`]
/// read or write: the default, or a particular output's own (named by the same key
/// [`super::OutputInfo::key`]/[`super::OutputProfile::key`] carry). 1:1 with
/// [`app_core::EqEditTarget`], restated as a plain enum a shell can build from a key
/// string with no further lookup — there is no "get the targets" call beyond
/// [`crate::Core::output_profiles`], since `Default` is always valid and every other
/// target is exactly one profile in that list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EqEditTarget {
    Default,
    Output { key: String },
}

impl From<EqEditTarget> for app_core::EqEditTarget {
    fn from(target: EqEditTarget) -> Self {
        match target {
            EqEditTarget::Default => Self::Default,
            EqEditTarget::Output { key } => Self::Output(app_core::OutputKey::new(key)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_and_output_both_convert() {
        assert_eq!(
            app_core::EqEditTarget::from(EqEditTarget::Default),
            app_core::EqEditTarget::Default
        );
        assert_eq!(
            app_core::EqEditTarget::from(EqEditTarget::Output {
                key: "car".to_string()
            }),
            app_core::EqEditTarget::Output(app_core::OutputKey::new("car"))
        );
    }
}
