//! Settings, secrets and getting candles.

use crate::{
    AppError, Desk,
    ports::{Credential, Secret, SignInStep},
};
use signaldesk_domain::{
    market::{Instrument, Series, Timeframe},
    settings::Settings,
};

impl Desk {
    pub fn settings(&self) -> Result<Settings, AppError> {
        Ok(self.settings.load()?)
    }

    pub fn save_settings(&self, settings: &Settings) -> Result<(), AppError> {
        settings.validate()?;
        Ok(self.settings.save(settings)?)
    }

    /// Which secrets are there. Their values never leave.
    pub fn secrets_set(&self) -> Result<Vec<(Secret, bool)>, AppError> {
        Secret::ALL.into_iter().map(|s| Ok((s, self.secrets.get(s)?.is_some()))).collect()
    }

    /// An empty value forgets the secret.
    pub fn set_secret(&self, secret: Secret, value: &str) -> Result<(), AppError> {
        let value = value.trim();
        Ok(self.secrets.set(secret, (!value.is_empty()).then_some(value))?)
    }

    pub(crate) fn required(&self, secret: Secret) -> Result<String, AppError> {
        self.secrets.get(secret)?.ok_or(AppError::MissingSecret(secret))
    }

    pub fn signed_in(&self) -> Result<bool, AppError> {
        Ok(self.account.credential()?.is_some())
    }

    pub fn sign_in(&self, on_step: &mut dyn FnMut(SignInStep)) -> Result<(), AppError> {
        Ok(self.account.sign_in(on_step)?)
    }

    pub fn sign_out(&self) -> Result<(), AppError> {
        Ok(self.account.sign_out()?)
    }

    pub(crate) fn credential(&self) -> Result<Credential, AppError> {
        self.account.credential()?.ok_or(AppError::SignedOut)
    }

    /// The candles that have closed: stored ones, or made-up ones if the user chose those.
    pub(crate) fn series(&self, settings: &Settings, instrument: &Instrument, timeframe: Timeframe) -> Result<Series, AppError> {
        let now = self.clock.now();
        let series = if settings.sample_data {
            self.sample.series(&instrument.symbol, timeframe, settings.history, now)
        } else {
            self.candles.load(&instrument.symbol, timeframe)?
        };
        let series = series.closed(timeframe, now);
        if series.is_empty() { Err(AppError::NoData(format!("{} at {}", instrument.symbol, timeframe.name()))) } else { Ok(series) }
    }

    /// Downloads the whole watchlist's candles of one length. One that fails doesn't stop the others.
    pub fn refresh(&self, timeframe: Timeframe) -> Result<Vec<(String, AppError)>, AppError> {
        let settings = self.settings()?;
        if settings.sample_data {
            return Ok(Vec::new());
        }
        let key = self.required(Secret::TwelveDataKey)?;
        let mut problems = Vec::new();
        for instrument in &settings.instruments {
            let one = || -> Result<(), AppError> {
                let candles = self.market.fetch(&key, instrument, timeframe, settings.history)?;
                let series = Series::new(candles).closed(timeframe, self.clock.now());
                if series.is_empty() {
                    return Err(AppError::NoData(instrument.symbol.to_string()));
                }
                Ok(self.candles.save(&instrument.symbol, timeframe, &series)?)
            };
            if let Err(e) = one() {
                problems.push((instrument.symbol.to_string(), e));
            }
        }
        Ok(problems)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fakes::{World, desk};
    use signaldesk_domain::DomainError;

    #[test]
    fn only_good_settings_are_saved() {
        let (desk, _) = desk(World::default());
        let mut settings = desk.settings().unwrap();
        settings.history = 1;
        assert!(matches!(desk.save_settings(&settings), Err(AppError::Domain(DomainError::InvalidSettings(_)))));
        settings.history = 500;
        desk.save_settings(&settings).unwrap();
        assert_eq!(desk.settings().unwrap().history, 500);
    }

    #[test]
    fn secrets_are_trimmed_listed_and_forgotten() {
        let (desk, world) = desk(World::default());
        desk.set_secret(Secret::WebhookUrl, "  https://hook  ").unwrap();
        assert_eq!(world.secret(Secret::WebhookUrl).as_deref(), Some("https://hook"));
        assert!(desk.secrets_set().unwrap().contains(&(Secret::WebhookUrl, true)));
        desk.set_secret(Secret::WebhookUrl, " ").unwrap();
        assert_eq!(world.secret(Secret::WebhookUrl), None);
    }

    #[test]
    fn refreshing_needs_a_key_and_carries_on_after_a_failure() {
        let (desk, world) = desk(World::default());
        assert_eq!(desk.refresh(Timeframe::D1), Err(AppError::MissingSecret(Secret::TwelveDataKey)));
        desk.set_secret(Secret::TwelveDataKey, "k").unwrap();
        world.fail_fetch("MSFT");
        let problems = desk.refresh(Timeframe::D1).unwrap();
        assert_eq!(problems.len(), 1);
        assert_eq!(problems[0].0, "MSFT");
        assert_eq!(world.stored(), 3);
    }

    #[test]
    fn the_candles_fetched_and_analysed_are_of_the_length_asked_for() {
        let (desk, world) = desk(World::default());
        desk.set_secret(Secret::TwelveDataKey, "k").unwrap();
        assert_eq!(desk.settings().unwrap().timeframe, Timeframe::D1);
        assert!(desk.refresh(Timeframe::H1).unwrap().is_empty());
        let symbol = &desk.settings().unwrap().instruments[0].symbol;
        assert!(desk.chart(symbol, Timeframe::H1).is_ok());
        assert!(desk.chart(symbol, Timeframe::D1).is_err());
        let report = desk.analyse(Timeframe::H1, false).unwrap();
        assert_eq!(report.outcomes.len(), 4);
        assert!(report.outcomes.iter().all(|o| o.signal.timeframe == Timeframe::H1));
        assert_eq!(world.stored(), 4);
    }

    #[test]
    fn sample_data_is_never_downloaded_or_stored() {
        let (desk, world) = desk(World::sample());
        assert!(desk.refresh(Timeframe::D1).unwrap().is_empty());
        assert_eq!(world.stored(), 0);
    }
}
