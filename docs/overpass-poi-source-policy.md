# OpenStreetMap / Overpass policy for nearby POI search

**Checked:** 2026-12-02. This note covers explicit, user-initiated nearby searches from an offline-capable desktop app. It is a policy summary, not legal advice.

## Coverage and service limits

Overpass is a read-only API for querying selected OpenStreetMap (OSM) data. The main FOSSGIS instance at `https://overpass-api.de/api/interpreter` is listed as **global**; other public instances may cover only a region or a filtered subset, so check the chosen operator's coverage and terms. The main instance applies minute updates, but results can lag the OSM database by a few minutes; its response includes an `osm_base` timestamp. OSM is community-contributed, not an authoritative or exhaustive POI catalogue: OSMF does not guarantee the truthfulness, accuracy, or reliability of contributions, and public Overpass service availability is not guaranteed. An empty result therefore does not prove that no POI exists. ([Overpass instances and limitations](https://wiki.openstreetmap.org/wiki/Overpass_API); [Overpass manual: Commons](https://dev.overpass-api.de/overpass-doc/en/preface/commons.html); [OSMF Terms of Use](https://osmfoundation.org/wiki/Terms_of_Use))

The main instance's published guideline is at most **10,000 requests/day**, **1 GB/day**, and **10 minutes total processing/day**. For a regularly used app or website, the instance guidance says to divide these figures by 100—roughly **100 requests, 10 MB, and 6 seconds of processing/day**—and count all of the app's users together. These are usage guidelines, not an entitlement or availability promise. The instance is currently described as overloaded; avoid reliance on it for production-scale service. Commercial use should use a self-hosted or paid instance. ([Instance policy table](https://wiki.openstreetmap.org/wiki/Overpass_API#Instances_with_global_data_coverage))

## Request metadata and location disclosure

A typical Overpass nearby query encodes `around:radius,latitude,longitude` (radius in metres) plus the requested OSM tag filters (for example, shop or amenity types). Thus, when a search is submitted, the endpoint operator receives the search center at the precision included by the client, the radius, and the categories/tags being sought. Use HTTP **POST** so the query is in the request body rather than the URL; Overpass's developer example uses POST. POST does not hide the query from the endpoint operator. The operator also receives the connecting IP address and request metadata; the Overpass manual says its public rate limiter normally identifies a user by IP (IPv4 address or, currently, IPv6 /64). A supplied Overpass user key overrides that identity, so do not send one unless deliberately configured. A descriptive User-Agent identifies the app, not an individual user, unless the app adds such information itself. ([Overpass API developer example and instance policies](https://wiki.openstreetmap.org/wiki/Overpass_API); [Overpass manual: quotas](https://dev.overpass-api.de/overpass-doc/en/preface/commons.html))

For an explicit nearby search, this is a one-time location disclosure per submitted query—not a continuous GPS feed—unless the client separately sends repeated searches. Treat the query center as sensitive location data: trigger it only on the user's action, request no more precision or radius than needed, avoid putting coordinates in URLs or logs, and explain that the search contacts the selected Overpass operator. ([Overpass QL reference](https://wiki.openstreetmap.org/wiki/Overpass_API/Overpass_QL))

## User-Agent, pacing, and caching

For the FOSSGIS-operated main instance, send a valid HTTP `User-Agent` that identifies the application; a library's generic default is insufficient. Send a valid `Referer` where technically possible. The instance table also asks apps to provide a uniquely identifying `User-Agent` or `Referer`, forbids parallel scripts, and says to cache and rate-limit calls. Use one serialized request at a time. If the main instance returns HTTP **429 or 406**, its guidance is to pause **30 seconds** before another request. Respect each alternate provider's own policy; these are not universal Overpass-wide limits. Cache successful results locally to avoid repeat requests, but do not imply cached POIs are current: retain/display the query or data timestamp and make refresh an explicit action. No fixed POI-result cache lifetime is specified in the cited Overpass guidance. ([FOSSGIS server terms](https://www.fossgis.de/arbeitsgruppen/osm-server/nutzungsbedingungen/); [instance policies](https://wiki.openstreetmap.org/wiki/Overpass_API#Instances_with_global_data_coverage); [Overpass manual: quotas](https://dev.overpass-api.de/overpass-doc/en/preface/commons.html))

## Attribution and ODbL

OSM geodata is under the **Open Database License 1.0 (ODbL)**. OSMF says applications using OSM-based geocoding/search must credit OpenStreetMap. Its safe-harbour guidance calls for legible, understandable attribution near the work (or where users expect it), and a way to access the source and licence information. For a desktop app, provide visible credit such as **“Map data from OpenStreetMap”** and link it to [openstreetmap.org/copyright](https://www.openstreetmap.org/copyright); also make licence information easy to find in the app. A group of geocoding results need not carry attribution on every result if it does not form a Derivative Database. ([OSMF Attribution Guideline: geocoding and general requirements](https://osmfoundation.org/wiki/Licence/Attribution_Guidelines#Geocoding_(search)))

Attribution is not the same as Share-Alike. If OSM data or a Derivative Database is publicly distributed, ODbL Share-Alike applies to that database; a Produced Work may use other terms but has the ODbL's associated obligations, including providing the underlying data/derivative database or means to create it on request. A normal app is not automatically required to publish its entire source code. If POI results are accumulated, transformed, or redistributed as a database, assess the ODbL database rules rather than treating the cache as merely a display. ([OSMF Licence FAQ](https://osmfoundation.org/wiki/Licence/Licence_and_Legal_FAQ); [ODbL 1.0 text](https://opendatacommons.org/licenses/odbl/1-0/))

## SAS.Planet Rust client safeguards

The implemented client uses one request at a time, POST, a descriptive
application/version User-Agent and Referer, a 25-second timeout, a 112,000-byte
response cap, and an 80-request / 8,960,000-byte rolling 24-hour budget per
running process. It waits at least 15 seconds between requests, caches identical
successful searches in memory for 15 minutes, and waits 30 seconds after HTTP
429 or 406. The per-process budget is a conservative local safeguard, not a
shared quota guarantee: restarting the app resets it, and the Overpass
operator's regular-app guidance counts all users of the application together.
Use another operator or a self-hosted service if this usage profile is not
appropriate.
