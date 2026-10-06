#[macro_export]
macro_rules! separate_by {
    ($f:expr) => {
        let mut needs_separator = false;

        macro_rules! separate {
            ($action:expr) => {
                separate!();

                $action
            };
            () => {
                #[allow(unused_must_use)]
                {
                    if needs_separator {
                        $f;
                    }
                    needs_separator = false;
                }
            };
        }
    };
}
