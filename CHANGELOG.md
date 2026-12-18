# Changelog

## 0.1.0

- `kobikom_laravel::to(number)` with `send` and `queue`, through `POST /sms/create`, or
  `POST /sms/create-otp` for `.otp()` messages when `KOBIKOM_OTP` is on.
- Falls back to `laravel::sms` without credentials, so development and `sms::fake()` keep working.
- Turkish numbers in any common format; the cheapest encoding per message.
- Queued messages are encrypted, retried while Kobikom is unreachable, never sent twice
  (`customID`), and failed at once when Kobikom refuses them.
- `KobikomClient` for the credit, sender headers and gateways, and the `kobikom:check` command.
