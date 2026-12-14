# Roomcrow REST API v1

Bring your own system: lobby displays, Home Assistant, booking portals, scripts.

## Keys

Create a key in the panel under **Integrations > API keys**. It is shown once; only its SHA-256 is stored.
A key is either read-only or read + write. Send it as a bearer token. Limit: 120 requests per minute per key.

```
Authorization: Bearer rck_xxxxxxxx...
```

Times are Unix seconds or RFC 3339 strings (`2026-03-04T09:30:00+01:00`). Responses carry both forms.
Errors are `{"error": "..."}` with the usual HTTP status (401 bad key, 403 read-only key, 409 room busy, 429 rate limit).

## Endpoints

```
GET    /api/v1/rooms
GET    /api/v1/rooms/{id}/events?from=&to=     default: now .. +7 days, at most 62 days
POST   /api/v1/rooms/{id}/events               needs a write key
DELETE /api/v1/events/{id}                     needs a write key; imported calendar entries are read-only
GET    /api/v1/status                          free/busy now and next meeting per room
```

```sh
KEY=rck_...
H=https://roomcrow.local:8787
curl -k -H "Authorization: Bearer $KEY" $H/api/v1/rooms
curl -k -H "Authorization: Bearer $KEY" "$H/api/v1/rooms/1/events?from=2026-03-04T00:00:00Z&to=2026-03-05T00:00:00Z"
curl -k -H "Authorization: Bearer $KEY" -H 'Content-Type: application/json' \
     -d '{"title":"Planning","organizer":"Ayse","organizer_email":"ayse@firma.com","starts_at":"2026-03-04T09:00:00Z","ends_at":"2026-03-04T10:00:00Z"}' \
     $H/api/v1/rooms/1/events
curl -k -X DELETE -H "Authorization: Bearer $KEY" $H/api/v1/events/42
curl -k -H "Authorization: Bearer $KEY" $H/api/v1/status
```

`/status` returns, per room, `busy`, `current`, `next` and `free_until` (Unix seconds, null when busy or nothing is booked).
`organizer_email` is optional; when set (and outgoing e-mail is configured) a confirmation is sent.

## Webhooks

Panel: **Integrations > Webhooks**. Types: generic JSON, Slack, Microsoft Teams. Events: `booking.created`,
`booking.updated`, `booking.cancelled`, `meeting.started`, `meeting.ended`, `room.busy`, `room.free`,
`screen.online`, `screen.offline`. Failed deliveries are retried 3 times (1 s, 5 s, 25 s).

Generic body: `{"event": "...", "timestamp": "...", "data": {...}}` with the header
`X-Roomcrow-Signature: sha256=<hex>`, the HMAC-SHA256 of the raw body with your signing key.

```python
import hmac, hashlib
ok = hmac.compare_digest(sig, "sha256=" + hmac.new(secret, body, hashlib.sha256).hexdigest())
```

## E-mail booking

Give a room an address (Integrations > E-mail booking) and point one IMAP mailbox at Roomcrow. A calendar
invitation (`text/calendar`, METHOD:REQUEST, or an `.ics` attachment) that lists the room as an attendee books it;
a METHOD:CANCEL or a newer SEQUENCE from the same sender cancels or replaces it. Roomcrow answers with an
accept or decline (METHOD:REPLY) through the outgoing SMTP settings. The sender must pass DKIM/SPF (the
`Authentication-Results` header of your mail server) or belong to the allowed-domain list. A plain message with
the subject `book <room> <YYYY-MM-DD> <HH:MM>-<HH:MM> <title>` also books (allowed domains required, server local time).

## Outbound requests

Webhook and calendar-feed URLs are resolved and checked: loopback, link-local (169.254.x.x), unspecified,
multicast and broadcast addresses are refused, redirects are not followed blindly. Private LAN addresses are allowed.
