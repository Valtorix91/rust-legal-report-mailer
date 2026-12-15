use legal_report_mailer::{process_matter, InfraiClient, Matter};

fn block_on<F: std::future::Future>(future: F) -> F::Output {
    let waker = std::task::Waker::noop();
    let mut context = std::task::Context::from_waker(waker);
    let mut future = Box::pin(future);
    loop {
        match future.as_mut().poll(&mut context) {
            std::task::Poll::Ready(value) => return value,
            std::task::Poll::Pending => std::thread::yield_now(),
        }
    }
}

fn main() {
    let client = InfraiClient::from_environment().expect("set INFRAI_API_KEY before running");
    let recipient = std::env::args().nth(1)
        .or_else(|| std::env::var("INFRAI_RECIPIENT").ok())
        .filter(|value| !value.trim().is_empty())
        .expect("provide a recipient as the first argument or INFRAI_RECIPIENT");
    let matter = Matter { matter_id: "M-104".into(), user_email: recipient, signed_document: "signed.pdf".into(), deadline_days: 3 };
    let result = block_on(process_matter(&client, matter));
    println!("delivery result: {result:?}");
}
