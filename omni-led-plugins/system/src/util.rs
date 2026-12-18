use omni_led_api::cli_types::TemperatureUnit;

pub fn convert(temperature: f64, output_unit: TemperatureUnit) -> f64 {
    match output_unit {
        TemperatureUnit::Celsius => temperature,
        TemperatureUnit::Fahrenheit => temperature * 1.8 + 32.0,
    }
}
