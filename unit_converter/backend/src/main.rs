use actix_cors::Cors;
use actix_web::{
    App, HttpRequest, HttpResponse, HttpServer, Responder,
    http::{self, StatusCode},
    web,
};
use serde::{Deserialize, Serialize};
use std::convert::TryFrom;
use thiserror::Error;

#[derive(Default, Deserialize, Serialize)]
struct Request {
    from: String,
    to: String,
    value: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Length {
    Meter,
    Millimeter,
    Centimeter,
    Feet,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Weight {
    Kilogram,
    Pound,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Temperature {
    Celsius,
    Fahrenheit,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Unit {
    Length(Length),
    Weight(Weight),
    Temperature(Temperature),
}

#[derive(Debug, Error, Serialize)]
pub enum ConversionError {
    #[error("Unknown unit identifier: {0}")]
    UnknownUnit(String),

    #[error("Mismatch category: Cannot convert from {from} to {to}")]
    UnitMismatch { from: String, to: String },
}

impl TryFrom<&str> for Unit {
    type Error = ConversionError;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        match value.to_lowercase().trim() {
            "meter" => Ok(Unit::Length(Length::Meter)),
            "millimeter" => Ok(Unit::Length(Length::Millimeter)),
            "centimeter" => Ok(Unit::Length(Length::Centimeter)),
            "feet" => Ok(Unit::Length(Length::Feet)),

            "kilogram" => Ok(Unit::Weight(Weight::Kilogram)),
            "pound" => Ok(Unit::Weight(Weight::Pound)),

            "celsius" => Ok(Unit::Temperature(Temperature::Celsius)),
            "fahrenheit" => Ok(Unit::Temperature(Temperature::Fahrenheit)),

            _ => Err(ConversionError::UnknownUnit(value.to_string())),
        }
    }
}

pub struct ConversionContext {
    pub value: f64,
    pub from: Unit,
    pub to: Unit,
}

impl TryFrom<ConversionContext> for f64 {
    type Error = ConversionError;

    fn try_from(ctx: ConversionContext) -> Result<Self, Self::Error> {
        match (ctx.from, ctx.to) {
            (Unit::Length(f), Unit::Length(t)) => match (f, t) {
                (Length::Meter, Length::Feet) => Ok(ctx.value * 3.28084),
                (Length::Feet, Length::Meter) => Ok(ctx.value / 3.28084),
                (Length::Meter, Length::Millimeter) => Ok(ctx.value * 1000.0),
                (Length::Millimeter, Length::Meter) => Ok(ctx.value / 1000.0),
                (Length::Feet, Length::Millimeter) => Ok(ctx.value * 304.8),
                (Length::Millimeter, Length::Feet) => Ok(ctx.value / 304.8),
                (Length::Centimeter, Length::Millimeter) => Ok(ctx.value * 100.0),
                (Length::Millimeter, Length::Centimeter) => Ok(ctx.value / 100.0),
                (from_unit, to_unit) if from_unit == to_unit => Ok(ctx.value),
                _ => unreachable!(),
            },

            // --- 2. WEIGHT CONVERSIONS ---
            (Unit::Weight(f), Unit::Weight(t)) => match (f, t) {
                (Weight::Kilogram, Weight::Pound) => Ok(ctx.value * 2.20462),
                (Weight::Pound, Weight::Kilogram) => Ok(ctx.value / 2.20462),
                (from_unit, to_unit) if from_unit == to_unit => Ok(ctx.value),
                _ => unreachable!(),
            },

            // --- 3. TEMPERATURE CONVERSIONS ---
            (Unit::Temperature(f), Unit::Temperature(t)) => match (f, t) {
                (Temperature::Celsius, Temperature::Fahrenheit) => {
                    Ok((ctx.value * 9.0 / 5.0) + 32.0)
                }
                (Temperature::Fahrenheit, Temperature::Celsius) => {
                    Ok((ctx.value - 32.0) * 5.0 / 9.0)
                }
                (from_unit, to_unit) if from_unit == to_unit => Ok(ctx.value),
                _ => unreachable!(),
            },

            (invalid_from, invalid_to) => Err(ConversionError::UnitMismatch {
                from: format!("{:?}", invalid_from),
                to: format!("{:?}", invalid_to),
            }),
        }
    }
}

#[derive(Deserialize)]
pub struct IncomingRequest {
    pub from: String,
    pub to: String,
    pub value: f64,
}

#[derive(Serialize)]
pub struct OutgoingResponse {
    pub value: f64,
}

pub async fn convert(req: web::Json<IncomingRequest>) -> impl Responder {
    let from_unit = match Unit::try_from(req.from.as_str()) {
        Ok(unit) => unit,
        Err(err) => return HttpResponse::BadRequest().json(err.to_string()),
    };

    let to_unit = match Unit::try_from(req.to.as_str()) {
        Ok(unit) => unit,
        Err(err) => return HttpResponse::BadRequest().json(err.to_string()),
    };

    let context = ConversionContext {
        value: req.value,
        from: from_unit,
        to: to_unit,
    };

    match f64::try_from(context) {
        Ok(converted_result) => HttpResponse::Ok().json(OutgoingResponse {
            value: converted_result,
        }),
        Err(conversion_error) => HttpResponse::BadRequest().body(conversion_error.to_string()),
    }
}

fn view_factory(cfg: &mut web::ServiceConfig) {
    cfg.route("/api/convert", web::post().to(convert));
}

#[actix_web::main]
async fn main() -> std::io::Result<()> {
    HttpServer::new(|| {
        let cors = Cors::default()
            .allowed_origin("http://localhost:8000") // Put your EXACT frontend URL/port here
            .allowed_origin("http://127.0.0.1:8000")
            .allowed_methods(vec!["GET", "POST"])
            .allowed_headers(vec![http::header::AUTHORIZATION, http::header::ACCEPT])
            .allowed_header(http::header::CONTENT_TYPE)
            .max_age(3600);
        App::new().wrap(cors).configure(view_factory)
    })
    .bind(("127.0.0.1", 3000))?
    .workers(4)
    .run()
    .await
}
