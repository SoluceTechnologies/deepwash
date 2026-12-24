use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

pub fn write_present_time() -> String {
    OffsetDateTime::now_utc().format(&Rfc3339).unwrap()
}
