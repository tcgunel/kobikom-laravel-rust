//! Sends through the crate, with the framework's HTTP fake standing in for Kobikom.
#![allow(clippy::unused_async)]

use kobikom_laravel::{ApiError, KobikomConfig, KobikomServiceProvider};
use laravel::foundation::ApplicationBuilder;
use laravel::http::client::{self, Request};
use laravel::sms;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

const ENDPOINT: &str = "https://kobikom.test:9588";
const PASSWORD: &str = "api-secret-123";

fn configure() -> ApplicationBuilder {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(KobikomServiceProvider);
        })
        .with_envs([
            ("KOBIKOM_USERNAME", "user@acme.test"),
            ("KOBIKOM_PASSWORD", PASSWORD),
            ("KOBIKOM_FROM", "ACME"),
            ("KOBIKOM_ENDPOINT", ENDPOINT),
        ])
}

fn create() -> Application {
    configure().create()
}

fn accepted(id: i64) -> client::FakeResponse {
    client::response().json(json!({ "err": null, "data": { "pkgID": id } }))
}

fn refused(status: u16, code: &str) -> client::FakeResponse {
    client::response()
        .status(status)
        .json(json!({ "err": { "status": status, "code": code, "message": code }, "data": null }))
}

fn body(request: &Request) -> Value {
    request.json().expect("the request has a JSON body")
}

#[laravel::test(app = create)]
async fn the_config_section_reads_the_environment_and_hides_the_password(app: Application) {
    let section = app.config().section::<KobikomConfig>().clone();

    assert_eq!(section.username, "user@acme.test");
    assert_eq!(section.from, "ACME");
    assert_eq!(section.endpoint, ENDPOINT);
    assert!(!section.otp);
    assert!(section.is_configured());
    assert!(!format!("{section:?}").contains(PASSWORD));
}

#[laravel::test(app = create)]
async fn a_message_is_sent_with_basic_auth_and_a_normalized_number(_app: Application) -> laravel::Result<()> {
    let http = client::fake().with("kobikom.test*", accepted(42));

    let sent = kobikom_laravel::to("+90 555 123 45 67")
        .send("Ödeme günü yaklaşıyor")
        .await?;

    assert_eq!(sent.package_id, Some(42));
    http.assert_sent_count(1);
    let request = &http.sent()[0];
    assert_eq!(request.url(), format!("{ENDPOINT}/sms/create"));
    assert!(
        request
            .header("authorization")
            .is_some_and(|value| value.starts_with("Basic "))
    );
    let body = body(request);
    assert_eq!(body["number"], "905551234567");
    assert_eq!(body["sender"], "ACME");
    assert_eq!(body["content"], "Ödeme günü yaklaşıyor");
    assert_eq!(body["encoding"], 1);
    assert_eq!(body["type"], 1);
    assert_eq!(body["sendingType"], 0);
    assert_eq!(body["commercial"], false);
    assert!(body["customID"].as_str().is_some_and(|id| !id.is_empty()));

    Ok(())
}

#[laravel::test]
async fn a_one_time_code_uses_the_otp_route_only_when_it_is_turned_on() -> laravel::Result<()> {
    let app = configure().with_env("KOBIKOM_OTP", "true").create();
    app.scope(async || {
        let http = client::fake().with("kobikom.test*", accepted(7));

        kobikom_laravel::to("05551234567").otp().send("Kodunuz: 913642").await?;

        let request = &http.sent()[0];
        assert_eq!(request.url(), format!("{ENDPOINT}/sms/create-otp"));
        let body = body(request);
        assert_eq!(body["number"], "905551234567");
        assert!(body.get("title").is_none());

        Ok::<_, laravel::Error>(())
    })
    .await?;

    create()
        .scope(async || {
            let http = client::fake().with("kobikom.test*", accepted(8));

            kobikom_laravel::to("05551234567").otp().send("Kodunuz: 913642").await?;

            assert_eq!(http.sent()[0].url(), format!("{ENDPOINT}/sms/create"));

            Ok::<_, laravel::Error>(())
        })
        .await
}

#[laravel::test(app = create)]
async fn a_refusal_carries_kobikoms_code(_app: Application) {
    let _http = client::fake().with("kobikom.test*", refused(417, "ERR_INVALID_SMS_SENDER"));

    let error = kobikom_laravel::to("+905551234567")
        .send("Merhaba")
        .await
        .expect_err("Kobikom refused the header");

    let refusal = error
        .chain()
        .find_map(|source| source.downcast_ref::<ApiError>())
        .expect("an ApiError is in the chain");
    assert_eq!(refusal.status(), 417);
    assert_eq!(refusal.code(), "ERR_INVALID_SMS_SENDER");
    assert!(!refusal.is_temporary());
}

#[laravel::test(app = create)]
async fn a_retry_kobikom_already_accepted_counts_as_sent(_app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("kobikom.test*", refused(400, "ERR_SMS_PKG_CUSTOM_ID_DUPLICATION"));

    let sent = kobikom_laravel::to("+905551234567").send("Merhaba").await?;

    assert_eq!(sent.package_id, None);
    Ok(())
}

#[laravel::test(app = create)]
async fn a_queued_message_sends_through_the_worker(_app: Application) -> laravel::Result<()> {
    let http = client::fake().with("kobikom.test*", accepted(9));

    kobikom_laravel::to("+905551234567").queue("Kodunuz: 111222").await?;

    http.assert_sent(|request| body(request)["content"] == "Kodunuz: 111222");
    Ok(())
}

#[laravel::test(app = create)]
async fn a_number_kobikom_cannot_take_fails_before_any_request(_app: Application) {
    let http = client::fake();

    assert!(kobikom_laravel::to("12345").send("Merhaba").await.is_err());

    http.assert_nothing_sent();
}

#[laravel::test]
async fn without_credentials_messages_go_to_laravel_sms() -> laravel::Result<()> {
    let app = Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(KobikomServiceProvider);
        })
        .create();

    app.scope(async || {
        let http = client::fake();
        let fake = sms::fake();

        kobikom_laravel::to("+905551234567").queue("Merhaba").await?;
        kobikom_laravel::to("+905551234567").send("Selam").await?;

        fake.assert_queued_where(|message| message.text() == "Merhaba");
        fake.assert_sent_where(|message| message.text() == "Selam");
        http.assert_nothing_sent();

        Ok::<_, laravel::Error>(())
    })
    .await
}

#[laravel::test(app = create)]
async fn the_client_reads_credit_headers_and_gateways(_app: Application) -> laravel::Result<()> {
    let _http = client::fake()
        .with("*/user/credit", json!({ "err": null, "data": { "credit": 50000 } }))
        .with(
            "*/sms/list-sender",
            json!({ "err": null, "data": { "stats": { "totalRecord": 1 }, "list": [
                { "uuid": "s1", "status": 1, "title": "ACME", "gateways": ["g1"] }
            ] } }),
        )
        .with(
            "*/sms/list-gateway",
            json!({ "err": null, "data": { "stats": { "totalRecord": 1 }, "list": [
                { "uuid": "g1", "title": "SMPP", "isOTP": false, "senders": ["ACME"] }
            ] } }),
        );
    let client = kobikom_laravel::client();

    assert_eq!(client.credit().await?, 50000);
    let senders = client.senders().await?;
    assert!(senders[0].is_approved());
    assert_eq!(senders[0].title, "ACME");
    assert!(!client.gateways().await?[0].is_otp);

    Ok(())
}
