# Page-wide third-party analytics review

**Issue:** [#309](https://github.com/willjasen/wallace-thrasher/issues/309)

## Current integrations

### Cloudflare Web Analytics

`jekyll/_includes/analytics.html` loads Cloudflare Web Analytics from
`static.cloudflareinsights.com/beacon.min.js` with the site beacon token
`a8263037491f4ee38a5cb5a2079a3378`. The include is rendered through
`jekyll/_includes/header.html`, so it is present on pages that use the shared
header include.

The custom `jekyll/404.html` page also contains a direct Cloudflare beacon
script. This is separate from the shared include and means the 404 page has
Cloudflare analytics but not Google Analytics.

### Google Analytics

The same `jekyll/_includes/analytics.html` include loads Google Tag from
`googletagmanager.com/gtag/js?id=G-874FG8X2KD` and immediately configures the
`G-874FG8X2KD` property. Google Analytics can provide the standard page-view
and event data associated with that property; no custom events or `gtag`
conversion calls are present in the Jekyll source.

## Loading scope

Both integrations are included in the shared header include, rather than on a
single collection or a small set of pages. The 404 page is an exception: it
duplicates the Cloudflare script instead of using both analytics integrations.
There are no Jekyll front-matter flags or environment checks around either
provider, so their scripts are rendered for local builds and production builds
alike unless the final HTML or hosting environment behaves differently.

No source code currently distinguishes the purpose of each integration or
defines reporting requirements, retention rules, consent behavior, or an
advertising audience. The beacon token and Google measurement ID are public
configuration values, not secrets.

## Assessment

Running both providers is redundant when the only known requirement is basic
traffic measurement. Cloudflare Web Analytics and Google Analytics can report
page visits, but they collect data and make third-party requests through
different services and will not necessarily produce identical metrics.

The privacy and performance costs are material enough that the decision should
not be implicit:

- Two providers increase external network dependencies and can expose visitors
  to tracking and third-party data transfer.
- Consent or privacy-policy requirements may differ for the two providers.
- Cloudflare's deferred beacon and Google's asynchronous tag are less likely
  than an ordinary blocking script to delay rendering, but they still add
  DNS/TLS, JavaScript, and reporting requests.
- Google Analytics is commonly used for broader behavioral and conversion
  analysis; removing it could lose features or historical continuity that are
  not represented anywhere in this repository.
- Cloudflare Web Analytics may be the simpler privacy-oriented provider for
  aggregate traffic, but the repository has no documented owner requirement
  that establishes it as a complete replacement.

## Recommendation

Do not remove or consolidate either integration as part of this assessment.
The source does not establish which service owns the analytics requirement,
whether both properties provide required reports, or what consent rules apply.

Keep the current behavior temporarily, and follow up by confirming the
answer to this question: **Which traffic, audience, or conversion reports must
be preserved?**

If basic page-view reporting is sufficient and Google Analytics provides no
unique required report, a follow-up change should likely retain Cloudflare
and remove Google Analytics. Cloudflare is also the lower-complexity default
if privacy minimization and a smaller analytics toolset are priorities.
Conversely, preserve Google Analytics if existing dashboards, conversion
tracking, or historical continuity are important.

## Follow-up changes

Before changing the current integration:

1. Document the owner-approved analytics provider and required reports.
2. Confirm consent/banner and privacy-policy requirements for the selected
   provider.
3. Decide whether analytics should run in local builds or only in production.
4. Centralize normal-page and 404 behavior in one include or layout instead of
   maintaining separate scripts.

After that decision, make only one provider change:

- If Cloudflare remains, remove the Google tag and the direct 404 Cloudflare
  duplication in favor of the shared, provider-configured include.
- If Google remains, remove Cloudflare and document the intended Google
  reports/events.
- If both remain, document the separate purpose of each provider and add
  environment/configuration guards so there is no accidental local or
  development tracking.
