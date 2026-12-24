use ardia_ui::i18n;
use ardia_ui::updater_types::PendingUpdate;

#[test]
fn a_renamed_build_shows_its_own_name_in_lines_built_at_runtime() {
    assert!(i18n::set_brand("Ardios"));

    assert_eq!(ardia_ui::settings::updates::app(), "Ardios");
    assert_eq!(ardia_ui::import::steps::APP.to_string(), "Ardios");
    assert_eq!(ardia_ui::onboarding::intro::wordmark(), "Ardios");

    let downloading = PendingUpdate::downloading("0.1.2", 0, None);
    assert_eq!(
        ardia_ui::sidebar::update_button::tip(&downloading),
        "Downloading Ardios 0.1.2…"
    );

    assert_eq!(
        i18n::text("Ardia 0.1.1 is available.").as_ref(),
        "Ardios 0.1.1 is available."
    );
    assert_eq!(i18n::text("Little Ardia").as_ref(), "Little Ardios");
    assert_eq!(i18n::text("ArdiaCore").as_ref(), "ArdiaCore");
}
