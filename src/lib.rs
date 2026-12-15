use std::env;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ServiceError {
    MissingApiKey,
    InvalidMatter,
    Api(String),
    Transport(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Matter {
    pub matter_id: String,
    pub user_email: String,
    pub signed_document: String,
    pub deadline_days: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct EmailRequest {
    pub to: String,
    pub subject: String,
    pub body: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmailResult {
    pub message_id: String,
}

pub trait MailTransport {
    fn send(&self, request: &EmailRequest) -> Result<EmailResult, ServiceError>;
}

pub struct InfraiClient {
    pub api_key: String,
}

impl InfraiClient {
    pub fn from_environment() -> Result<Self, ServiceError> {
        let api_key = env::var("INFRAI_API_KEY").map_err(|_| ServiceError::MissingApiKey)?;
        if api_key.trim().is_empty() {
            return Err(ServiceError::MissingApiKey);
        }
        Ok(Self { api_key })
    }

    pub fn email_send_request(&self, request: &EmailRequest) -> String {
        format!(
            "POST /v1/email/send\nAuthorization: Bearer {}\n{}",
            self.api_key,
            serde_json::to_string(request).expect("email request is serializable")
        )
    }

    pub fn parse_envelope(&self, envelope: &str) -> Result<EmailResult, ServiceError> {
        let value: serde_json::Value = serde_json::from_str(envelope)
            .map_err(|_| ServiceError::Api(envelope.to_owned()))?;
        if value.get("ok").and_then(|v| v.as_bool()) != Some(true) {
            return Err(ServiceError::Api(envelope.to_owned()));
        }
        let message_id = value.get("data")
            .and_then(|v| v.get("message_id"))
            .and_then(|v| v.as_str())
            .filter(|id| !id.is_empty())
            .ok_or_else(|| ServiceError::Api(envelope.to_owned()))?;
        Ok(EmailResult { message_id: message_id.to_owned() })
    }
}

impl MailTransport for InfraiClient {
    fn send(&self, request: &EmailRequest) -> Result<EmailResult, ServiceError> {
        let response = reqwest::blocking::Client::builder()
            .timeout(std::time::Duration::from_secs(60))
            .build()
            .map_err(|error| ServiceError::Transport(error.to_string()))?
            .post("https://api.infrai.cc/v1/email/send")
            .bearer_auth(&self.api_key)
            .json(request)
            .send()
            .map_err(|error| ServiceError::Transport(error.to_string()))?;
        let status = response.status();
        let envelope = response.text()
            .map_err(|error| ServiceError::Transport(error.to_string()))?;
        if !status.is_success() {
            return Err(ServiceError::Api(format!("HTTP {status}: {envelope}")));
        }
        self.parse_envelope(&envelope)
    }
}

pub fn intake(matter: Matter) -> Result<Matter, ServiceError> {
    if matter.matter_id.trim().is_empty() || matter.user_email.trim().is_empty() {
        return Err(ServiceError::InvalidMatter);
    }
    Ok(matter)
}

pub fn report_email(matter: &Matter) -> EmailRequest {
    EmailRequest {
        to: matter.user_email.clone(),
        subject: format!("Matter {} report", matter.matter_id),
        body: format!(
            "Signed document delivery for matter {}. PDF report: report-{}.pdf. Follow-up deadline: {} days.",
            matter.matter_id, matter.matter_id, matter.deadline_days
        ),
    }
}

pub fn deadline_follow_up(matter: &Matter) -> Option<EmailRequest> {
    (matter.deadline_days <= 3).then(|| EmailRequest {
        to: matter.user_email.clone(),
        subject: format!("Deadline follow-up for {}", matter.matter_id),
        body: format!("Please review the signed document for matter {} before the deadline.", matter.matter_id),
    })
}

pub async fn process_matter<T: MailTransport>(transport: &T, matter: Matter) -> Result<Vec<EmailResult>, ServiceError> {
    let matter = intake(matter)?;
    let mut sent = vec![transport.send(&report_email(&matter))?];
    if let Some(follow_up) = deadline_follow_up(&matter) {
        sent.push(transport.send(&follow_up)?);
    }
    Ok(sent)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_success_and_rejects_failed_or_missing_delivery() {
        let client = InfraiClient { api_key: "test".into() };
        assert_eq!(client.parse_envelope(r#"{ "ok": true, "data": { "message_id": "sent-123" } }"#).unwrap().message_id, "sent-123");
        assert!(client.parse_envelope(r#"{"ok":false,"error":{"message":"failed"}}"#).is_err());
        assert!(client.parse_envelope(r#"{"ok":true,"data":{}}"#).is_err());
    }

    #[test]
    fn serializes_email_text_without_corrupting_json() {
        let request = EmailRequest { to: "legal@example.test".into(), subject: "A \"quote\"".into(), body: "line one\nline two\\end".into() };
        let value: serde_json::Value = serde_json::from_str(&serde_json::to_string(&request).unwrap()).unwrap();
        assert_eq!(value["subject"], request.subject);
        assert_eq!(value["body"], request.body);
    }

    #[test]
    fn sends_follow_up_when_deadline_is_near() {
        let matter = Matter { matter_id: "M-104".into(), user_email: "legal@example.test".into(), signed_document: "signed.pdf".into(), deadline_days: 3 };
        assert!(deadline_follow_up(&matter).is_some());
        assert_eq!(report_email(&matter).to, "legal@example.test");
    }

    #[test]
    fn keeps_later_deadlines_to_the_report_only() {
        let matter = Matter { matter_id: "M-105".into(), user_email: "legal@example.test".into(), signed_document: "signed.pdf".into(), deadline_days: 10 };
        assert!(deadline_follow_up(&matter).is_none());
    }
}
