---

---
// These 3 lines above must stay because they are used like front matter for Jekyll to process

// Globals read by load-search-with-progress.html — initialized once, preserved across re-executions
window.dataLoaded = window.dataLoaded || false;
window.albumDataLoadedPercentage = window.albumDataLoadedPercentage || 0;
window.trackDataLoadedPercentage = window.trackDataLoadedPercentage || 0;
window.searchLoadError = window.searchLoadError || null;

// search.js
;(function() {
if (window._wtSearchLoaded) return;
window._wtSearchLoaded = true;

const BASE_URL = '{{ site.baseurl }}';
const SEARCH_INDEX_VERSION = '{{ site.docfind_search_version }}';
const INDEXABLE_BUILD = {{ site.indexable | default: false | jsonify }};
const SPEAKER_WIKIPEDIA_URLS = {{ site.data.speaker_wikipedia | jsonify }};

function appendSpeakerName(container, speakerName, options) {
    const name = String(speakerName || 'Unknown speaker');
    const wikipediaUrl = SPEAKER_WIKIPEDIA_URLS[name];
    const suffix = options && options.suffix ? options.suffix : '';

    if (wikipediaUrl) {
        const link = document.createElement('a');
        link.className = 'speaker-wikipedia-link';
        link.href = wikipediaUrl;
        link.target = '_blank';
        link.rel = 'noopener noreferrer';
        link.textContent = name;
        link.setAttribute('aria-label', `${name} on Wikipedia`);
        container.appendChild(link);
    } else {
        container.appendChild(document.createTextNode(name));
    }
    if (suffix) container.appendChild(document.createTextNode(suffix));
}

function appendSearchLinkedText(container, text, phrase, href, ariaLabel) {
    const sourceText = String(text || '');
    const searchPhrase = String(phrase || '').trim();
    if (!sourceText || !searchPhrase) {
        container.appendChild(document.createTextNode(sourceText));
        return;
    }

    const escapedPhrase = searchPhrase.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
    const matcher = new RegExp(escapedPhrase, 'gi');
    let cursor = 0;
    let match;
    while ((match = matcher.exec(sourceText)) !== null) {
        container.appendChild(document.createTextNode(sourceText.slice(cursor, match.index)));
        const link = document.createElement('a');
        link.href = href;
        link.setAttribute('aria-label', ariaLabel);
        link.textContent = match[0];
        container.appendChild(link);
        cursor = match.index + match[0].length;
    }
    container.appendChild(document.createTextNode(sourceText.slice(cursor)));
}

function trackUrl(albumSlug, trackSlug) {
    const album = encodeURIComponent(albumSlug);
    const track = encodeURIComponent(trackSlug);
    return INDEXABLE_BUILD
        ? `${BASE_URL}/tracks/${album}/${track}/`
        : `${BASE_URL}/tracks/?album=${album}&track=${track}`;
}

// Add a function to get URL parameters
function getUrlParameter(name) {
    name = name.replace(/[\[]/, '\\[').replace(/[\]]/, '\\]');
    const regex = new RegExp('[\\?&]' + name + '=([^&#]*)');
    const results = regex.exec(window.location.search);
    return results === null ? '' : decodeURIComponent(results[1].replace(/\+/g, ' '));
}

// Generalize the URL parameter handling
function handleSearchParameter() {
    const searchParam = getUrlParameter('search');
    if (searchParam) {
        // Determine the input field based on the page context
        const subtitlesSearchInput = document.querySelector('#subtitles-search-input');
        const speakersSearchInput = document.querySelector('#speakers-search-input');
        const aliasesSearchInput = document.querySelector('#aliases-search-input');
        const establishmentsSearchInput = document.querySelector('#establishments-search-input');

        if (subtitlesSearchInput) {
            subtitlesSearchInput.value = searchParam;
            subtitlesSearchInput.dispatchEvent(new Event('input', { bubbles: true }));
        } else if (speakersSearchInput) {
            speakersSearchInput.value = searchParam;
            speakersSearchInput.dispatchEvent(new Event('input', { bubbles: true }));
        } else if (aliasesSearchInput) {
            aliasesSearchInput.value = searchParam;
            aliasesSearchInput.dispatchEvent(new Event('input', { bubbles: true }));
        } else if (establishmentsSearchInput) {
            establishmentsSearchInput.value = searchParam;
            establishmentsSearchInput.dispatchEvent(new Event('input', { bubbles: true }));
        }
    }
}

// Return the total number of tracks across all albums
function getTotalTracks(data) {
    return Object.values(data).reduce(
        (albumAcc, albums) =>
            albumAcc + albums.reduce((trackAcc, album) => trackAcc + album.Tracks.length, 0),
        0
    );
}

function searchTokens(text) {
    return String(text || '').trim().split(/\s+/)
        .map(word => word.replace(/^[^\p{L}\p{N}]+|[^\p{L}\p{N}]+$/gu, '').toLowerCase())
        .filter(Boolean);
}

function editDistanceAtMostOne(left, right) {
    if (Math.abs(left.length - right.length) > 1) return false;
    if (left === right) return true;

    let leftIndex = 0;
    let rightIndex = 0;
    let differences = 0;
    while (leftIndex < left.length && rightIndex < right.length) {
        if (left[leftIndex] === right[rightIndex]) {
            leftIndex++;
            rightIndex++;
            continue;
        }

        differences++;
        if (differences > 1) return false;
        if (left.length > right.length) {
            leftIndex++;
        } else if (right.length > left.length) {
            rightIndex++;
        } else {
            leftIndex++;
            rightIndex++;
        }
    }
    return differences + (leftIndex < left.length || rightIndex < right.length ? 1 : 0) <= 1;
}

function matchesSearchTerms(text, query) {
    const terms = searchTokens(query);
    const indexedTokens = searchTokens(text);
    return terms.length > 0 && terms.every(term => indexedTokens.some(token =>
        token === term ||
        (term.length >= 3 && token.startsWith(term)) ||
        (term.length >= 3 && editDistanceAtMostOne(term, token))
    ));
}

function speakerDocumentKey(albumTitle, trackTitle, speaker) {
    return JSON.stringify([albumTitle, trackTitle, speaker]);
}

/*
    Yield control back to the browser's task queue, breaking up long tasks and
    preventing 'setTimeout handler took Xms' violations in DevTools.
*/
const yieldToMain = () => new Promise(resolve => setTimeout(resolve, 0));

/*
    Load the source data and the build-generated docfind indexes.
*/
async function main(callback) {
    try {
        const [catalogData, subtitleSearchEngine, speakerSearchEngine, manifestResponse] = await Promise.all([
            window.WallaceThrasherAPI.getData(),
            import(`${BASE_URL}/assets/docfind/${SEARCH_INDEX_VERSION}/subtitles/docfind.js`),
            import(`${BASE_URL}/assets/docfind/${SEARCH_INDEX_VERSION}/speakers/docfind.js`),
            fetch(`${BASE_URL}/assets/docfind/${SEARCH_INDEX_VERSION}/search.json`)
        ]);
        await Promise.all([subtitleSearchEngine.init(), speakerSearchEngine.init()]);
        const manifest = manifestResponse.ok ? await manifestResponse.json() : { subtitles: 1000, speakers: 1000 };
        const subtitleSearch = subtitleSearchEngine.default;
        const speakerSearch = speakerSearchEngine.default;
        const trackDetailsCache = new Map();

        async function getTrackDetails(albumSlug, trackSlug) {
            const key = `${albumSlug}\u0000${trackSlug}`;
            if (!trackDetailsCache.has(key)) {
                trackDetailsCache.set(key, window.WallaceThrasherAPI.getTrack(albumSlug, trackSlug));
            }
            try {
                return await trackDetailsCache.get(key);
            } catch (error) {
                trackDetailsCache.delete(key);
                throw error;
            }
        }

        function parseIndexHref(href, expectedPrefix) {
            const parts = String(href || '').split('|||');
            if (parts.length !== 4 || parts[0] !== expectedPrefix) return null;
            return { albumSlug: parts[1], trackSlug: parts[2], index: parts[3] };
        }

        async function resolveSubtitleIndexResult(result) {
            const location = parseIndexHref(result.href, 'subtitle');
            if (!location) return null;
            const details = await getTrackDetails(location.albumSlug, location.trackSlug);
            if (!details) return null;
            const subtitle = (details.track.Subtitles || []).find(item =>
                String(item.Index) === String(location.index)
            );
            if (!subtitle) return null;
            return {
                Album: details.album.Album,
                Album_Year: details.album.Year,
                Album_Picture: details.album.Album_Picture,
                Album_Slug: details.album.Album_Slug,
                Album_USB_Directory: details.album.USB_Directory,
                Track_Number: details.track.Track_Number,
                Track_Slug: details.track.Track_Slug,
                Track_Subtitles: details.track.Subtitles,
                Track_Title: details.track.Track_Title,
                Track_USB_Filename: details.track.USB_Filename,
                Track_Aliases: (Array.isArray(details.track.Aliases) ? details.track.Aliases : (details.track.Aliases ? [details.track.Aliases] : [])),
                Track_Establishments: (Array.isArray(details.track.Establishments) ? details.track.Establishments : (details.track.Establishments ? [details.track.Establishments] : [])),
                Subtitle_Index: subtitle.Index,
                Speaker: subtitle.Speaker,
                Text: subtitle.Text,
                StartTime: subtitle["Start Time"],
                EndTime: subtitle["End Time"],
                Whisper_Model: details.track.Whisper_Model
            };
        }

        async function resolveSpeakerIndexResult(result) {
            const location = parseIndexHref(result.href, 'speaker');
            if (!location) return null;
            const details = await getTrackDetails(location.albumSlug, location.trackSlug);
            if (!details) return null;
            const subtitle = (details.track.Subtitles || []).find(item =>
                String(item.Index) === String(location.index)
            );
            const speaker = String(subtitle && subtitle.Speaker || '').trim();
            if (!speaker) return null;
            return {
                Album: details.album.Album,
                Album_Year: details.album.Year,
                Album_Picture: details.album.Album_Picture,
                Album_Slug: details.album.Album_Slug,
                Track_Number: details.track.Track_Number,
                Track_Slug: details.track.Track_Slug,
                Track_Title: details.track.Track_Title,
                Speaker: speaker
            };
        }

        // Build a track-level alias docs array
        function buildTrackAliasDocs(rawData) {
            let startTimeInMilliseconds = Date.now();
            let trackDocs = [];
            if (rawData && rawData.Albums) {
                rawData.Albums.forEach(album => {
                    album.Tracks.forEach(track => {
                        trackDocs.push({
                            id: `${album.Album}|||${track.Track_Title}`,
                            Album: album.Album,
                            Album_Year: album.Year,
                            Album_Slug: album.Album_Slug,
                            Track_Number: track.Track_Number,
                            Track_Title: track.Track_Title,
                            Track_Slug: track.Track_Slug,
                            Aliases: (Array.isArray(track.Aliases) ? track.Aliases : (track.Aliases ? [track.Aliases] : [])),
                            Album_Picture: album.Album_Picture
                        });
                    });
                });
            }
            let endTimeInMilliseconds = Date.now();
            console.log("Building track alias docs took", (endTimeInMilliseconds - startTimeInMilliseconds), "milliseconds.");
            return trackDocs;
        }

        await yieldToMain();
        const trackAliasDocs = buildTrackAliasDocs(catalogData);

        // Build a track-level establishment docs array
        function buildTrackEstablishmentDocs(rawData) {
            let startTimeInMilliseconds = Date.now();
            let trackDocs = [];
            if (rawData && rawData.Albums) {
                rawData.Albums.forEach(album => {
                    album.Tracks.forEach(track => {
                        trackDocs.push({
                            id: `${album.Album}|||${track.Track_Title}`,
                            Album: album.Album,
                            Album_Year: album.Year,
                            Album_Slug: album.Album_Slug,
                            Track_Number: track.Track_Number,
                            Track_Title: track.Track_Title,
                            Track_Slug: track.Track_Slug,
                            Establishments: (Array.isArray(track.Establishments) ? track.Establishments : (track.Establishments ? [track.Establishments] : [])),
                            Album_Picture: album.Album_Picture
                        });
                    });
                });
            }
            let endTimeInMilliseconds = Date.now();
            console.log("Building track establishment docs took", (endTimeInMilliseconds - startTimeInMilliseconds), "milliseconds.");
            return trackDocs;
        }

        await yieldToMain();
        const trackEstablishmentDocs = buildTrackEstablishmentDocs(catalogData);

        async function getSpeakerMatches(query) {
            const results = await speakerSearch(query, manifest.speakers || 1000);
            const resolved = await Promise.all(results.map(resolveSpeakerIndexResult));
            return resolved.filter(doc => doc && matchesSearchTerms(doc.Speaker, query));
        }

        async function getNumberOfTracksThatAlexTrebekIsIn() {
            const results = await getSpeakerMatches("Alex Trebek");
            return new Set(results.map(doc => speakerDocumentKey(doc.Album, doc.Track_Title, String(doc.Speaker || '').trim()))).size;
        }
        
        // Function to programmatically run the speakers search for "Alex Trebek"
        async function runSpeakerSearchForAlexTrebek() {
            const resultsContainer = document.querySelector('#alex-tracks-span');
            if (!resultsContainer) return; // Only run on the Alex Trebek page

            const results = await getSpeakerMatches("Alex Trebek");
            resultsContainer.innerHTML = '';
            let tracksWithSpeaker = new Set();
            results.forEach(function (result) {
                const matchedDoc = result;
                const key = createKey(matchedDoc.Album, matchedDoc.Track_Title, matchedDoc.Speaker);
                if (!tracksWithSpeaker.has(key)) {
                    tracksWithSpeaker.add(key);
                    const albumAndTitleItem = document.createElement('li');
                    albumAndTitleItem.className = 'alex-track-item';

                    const albumImage = document.createElement('img');
                    albumImage.className = 'alex-track-image';
                    albumImage.src = `${BASE_URL}/assets/img/albums/${matchedDoc.Album_Picture}`;
                    albumImage.alt = matchedDoc.Album;
                    albumImage.width = 32;
                    albumImage.height = 32;

                    const textContainer = document.createElement('span');
                    const trackTitle = document.createElement('a');
                    trackTitle.className = 'alex-track-title';
                    trackTitle.href = trackUrl(matchedDoc.Album_Slug, matchedDoc.Track_Slug);
                    trackTitle.textContent = matchedDoc.Track_Title;

                    const albumTitle = document.createElement('span');
                    albumTitle.className = 'alex-track-album';
                    albumTitle.textContent = matchedDoc.Album;

                    textContainer.appendChild(trackTitle);
                    textContainer.appendChild(albumTitle);
                    albumAndTitleItem.appendChild(albumImage);
                    albumAndTitleItem.appendChild(textContainer);
                    resultsContainer.appendChild(albumAndTitleItem);
                }
            });
        }

        // Set up the subtitles search input listener (delegated so it survives soft-nav DOM swaps)
        window.fileMap = window.fileMap || {};
        let subtitleSearchRequest = 0;
        document.addEventListener('input', async function (e) {
            if (!e.target.matches('#subtitles-search-input')) return;
            const input = e.target;
            const requestId = ++subtitleSearchRequest;
            // Preserve the current search in browser history so returning from
            // a result restores the same query and rendered result list.
            const searchUrl = new URL(window.location.href);
            if (input.value.trim()) {
                searchUrl.searchParams.set('search', input.value.trim());
            } else {
                searchUrl.searchParams.delete('search');
            }
            window.history.replaceState(window.history.state, '', searchUrl);

            const resultList = document.querySelector('#subtitles-search-results');
            const status = document.querySelector('#subtitles-search-status');
            if (!resultList) return;

            resultList.innerHTML = '';
            if (status) status.textContent = '';

            if (input.value.trim() != "") {
                const query = input.value.trim();
                const searchStartedAt = performance.now();
                let indexResults;
                try {
                    indexResults = await subtitleSearch(query, manifest.subtitles || 1000);
                } catch (error) {
                    if (requestId !== subtitleSearchRequest) return;
                    console.error('Subtitle search failed:', error);
                    if (status) status.textContent = 'Subtitle search failed. Please reload the page and try again.';
                    return;
                }
                if (requestId !== subtitleSearchRequest) return;
                const resolvedResults = await Promise.all(indexResults.map(resolveSubtitleIndexResult));
                if (requestId !== subtitleSearchRequest) return;
                const results = resolvedResults
                    .filter(doc => doc && matchesSearchTerms(doc.Text, query))
                    .sort(function (aDoc, bDoc) {
                        const aYear = Number(aDoc.Album_Year);
                        const bYear = Number(bDoc.Album_Year);
                        const yearDifference = (Number.isFinite(aYear) ? aYear : Infinity) -
                            (Number.isFinite(bYear) ? bYear : Infinity);

                        if (yearDifference !== 0) return yearDifference;

                        const albumDifference = aDoc.Album.localeCompare(bDoc.Album, undefined, {
                            numeric: true,
                            sensitivity: 'base'
                        });
                        if (albumDifference !== 0) return albumDifference;

                        const aTrackNumber = Number(aDoc.Track_Number);
                        const bTrackNumber = Number(bDoc.Track_Number);
                        const trackDifference = (Number.isFinite(aTrackNumber) ? aTrackNumber : Infinity) -
                            (Number.isFinite(bTrackNumber) ? bTrackNumber : Infinity);

                        if (trackDifference !== 0) return trackDifference;

                        return Number(aDoc.Subtitle_Index) - Number(bDoc.Subtitle_Index);
                    });

                // Group matching lines so each track is represented by one card.
                const groupedResults = new Map();
                results.forEach(function (matchedDoc) {
                        const trackKey = `${matchedDoc.Album_Slug}\u0000${matchedDoc.Track_Slug}`;
                        if (!groupedResults.has(trackKey)) {
                            groupedResults.set(trackKey, {
                                track: matchedDoc,
                                subtitles: []
                            });
                        }
                        groupedResults.get(trackKey).subtitles.push(matchedDoc);
                });

                const highlightPhrase = input.value.trim();
                groupedResults.forEach(function (group) {
                        const matchedDoc = group.track;
                        const albumAndTitleItem = document.createElement('li');
                        albumAndTitleItem.className = 'subtitle-search-result';

                        const albumImage = document.createElement('img');
                        albumImage.className = 'subtitle-search-result__artwork';
                        albumImage.src = `${BASE_URL}/assets/img/albums/${matchedDoc.Album_Picture}`;
                        albumImage.alt = '';
                        albumImage.width = 56;
                        albumImage.height = 56;
                        albumImage.loading = 'lazy';

                        const body = document.createElement('div');
                        body.className = 'subtitle-search-result__body';

                        const header = document.createElement('div');
                        header.className = 'subtitle-search-result__header';

                        const trackLink = document.createElement('a');
                        trackLink.className = 'subtitle-search-result__track';
                        trackLink.href = trackUrl(matchedDoc.Album_Slug, matchedDoc.Track_Slug);
                        trackLink.textContent = matchedDoc.Track_Title;
                        header.appendChild(trackLink);

                        const matchCount = document.createElement('span');
                        matchCount.className = 'subtitle-search-result__match-count';
                        matchCount.textContent = `${group.subtitles.length} ${group.subtitles.length === 1 ? 'match' : 'matches'}`;
                        header.appendChild(matchCount);

                        const album = document.createElement('div');
                        album.className = 'subtitle-search-result__album';
                        album.textContent = matchedDoc.Album;

                        const subtitleList = document.createElement('ul');
                        subtitleList.className = 'subtitle-search-result__lines';
                        group.subtitles.forEach(function (subtitle) {
                            const line = document.createElement('li');
                            line.className = 'subtitle-search-result__line';

                            let startTime = document.createElement('span');
                            startTime.className = 'subtitle-search-result__time';
                            startTime.textContent = subtitle.StartTime;

                            if (window.fileMap && Object.keys(window.fileMap).length > 0) {
                                const startTimeLink = document.createElement('a');
                                startTimeLink.className = 'subtitle-search-result__time';
                                startTimeLink.href = "#" + subtitle.StartTime;
                                startTimeLink.textContent = `Play at ${subtitle.StartTime}`;
                                startTimeLink.setAttribute('aria-label', `Play ${subtitle.Track_Title} at ${subtitle.StartTime}`);

                                const timeParts = subtitle.StartTime.split(":");
                                const hours = parseInt(timeParts[0], 10) || 0;
                                const minutes = parseInt(timeParts[1], 10) || 0;
                                const seconds = parseFloat(timeParts[2].replace(',', '.')) || 0;
                                const secondsConverted = (hours * 3600) + (minutes * 60) + seconds;
                                startTimeLink.addEventListener('click', function(e) {
                                    e.preventDefault();
                                    const usbFilename = subtitle.Track_USB_Filename || (subtitle.Track_Title + '.mp3');
                                    const matchingUrl = window.lpcPlayer && window.lpcPlayer.resolveTrackUrl(
                                        subtitle.Album_USB_Directory,
                                        usbFilename
                                    );
                                    if (!matchingUrl) {
                                        console.warn('No LPC USB audio found for', subtitle.Album, subtitle.Track_Title);
                                        return;
                                    }
                                    const audioPlayer = document.getElementById('audioPlayer');
                                    if (audioPlayer) {
                                        audioPlayer.src = matchingUrl;
                                        audioPlayer.currentTime = secondsConverted;
                                        window.lpcPlayer.setNowPlaying(
                                            subtitle.Album,
                                            subtitle.Track_Title,
                                            `${BASE_URL}/assets/img/albums/${subtitle.Album_Picture}`
                                        );
                                        audioPlayer.play();
                                    }
                                });
                                startTime = startTimeLink;
                            }

                            const quote = document.createElement('p');
                            quote.className = 'subtitle-search-result__quote';
                            const speaker = document.createElement('span');
                            speaker.className = 'subtitle-search-result__speaker';
                            appendSpeakerName(speaker, subtitle.Speaker, { suffix: ': ' });
                            quote.appendChild(speaker);
                            quote.appendChild(document.createTextNode('“'));
                            const separator = INDEXABLE_BUILD ? '?' : '&';
                            const subtitleHref = `${trackUrl(subtitle.Album_Slug, subtitle.Track_Slug)}${separator}highlight=${encodeURIComponent(highlightPhrase)}`;
                            appendSearchLinkedText(
                                quote,
                                subtitle.Text,
                                highlightPhrase,
                                subtitleHref,
                                `Open ${subtitle.Track_Title} and highlight this subtitle`
                            );
                            quote.appendChild(document.createTextNode('”'));

                            line.appendChild(quote);
                            line.appendChild(startTime);
                            subtitleList.appendChild(line);
                        });

                        body.appendChild(header);
                        body.appendChild(album);
                        body.appendChild(subtitleList);
                        albumAndTitleItem.appendChild(albumImage);
                        albumAndTitleItem.appendChild(body);
                        resultList.appendChild(albumAndTitleItem);
                });
                if (status) {
                    const subtitleLabel = results.length === 1 ? 'subtitle' : 'subtitles';
                    const trackLabel = groupedResults.size === 1 ? 'track' : 'tracks';
                    const elapsedMilliseconds = Math.round(performance.now() - searchStartedAt);
                    status.textContent = `${results.length.toLocaleString()} ${subtitleLabel} found in ${groupedResults.size.toLocaleString()} ${trackLabel} (${elapsedMilliseconds} ms)`;
                }
            }
        });

        // Set up the speakers search input listener (delegated)
        let speakerSearchRequest = 0;
        document.addEventListener('input', async function (e) {
            if (!e.target.matches('#speakers-search-input')) return;
            const input = e.target;
            const requestId = ++speakerSearchRequest;
            const searchStartedAt = performance.now();
            const resultList = document.querySelector('#speakers-search-results');
            resultList.replaceChildren();
            if (input.value.trim() === '') return;

            const query = input.value.trim();
            let results;
            try {
                results = await getSpeakerMatches(query);
            } catch (error) {
                if (requestId !== speakerSearchRequest) return;
                console.error('Speaker search failed:', error);
                const errorItem = document.createElement('li');
                errorItem.className = 'search-error';
                errorItem.textContent = 'Speaker search failed. Please reload the page and try again.';
                resultList.appendChild(errorItem);
                return;
            }
            if (requestId !== speakerSearchRequest) return;
            const searchWords = searchTokens(query);
            const speakerGroups = new Map();
            const tracksWithSpeaker = new Set();
            const matchingTracks = new Set();

                function groupKey(speakerName) {
                    return SPEAKER_WIKIPEDIA_URLS[speakerName] || speakerName.toLocaleLowerCase();
                }

            results.forEach(function (matchedDoc) {
                    const trackKey = createKey(matchedDoc.Album, matchedDoc.Track_Title, matchedDoc.Speaker);
                    if (tracksWithSpeaker.has(trackKey)) return;
                    tracksWithSpeaker.add(trackKey);
                    matchingTracks.add(createKey(matchedDoc.Album, matchedDoc.Track_Title, ''));

                    const key = groupKey(matchedDoc.Speaker);
                    if (!speakerGroups.has(key)) {
                        speakerGroups.set(key, { name: matchedDoc.Speaker, tracks: [] });
                    }
                    speakerGroups.get(key).tracks.push(matchedDoc);
            });

                // Curated public figures remain discoverable even before any
                // transcript lines have been assigned to them.
            Object.keys(SPEAKER_WIKIPEDIA_URLS).forEach(function (speakerName) {
                    const normalizedName = speakerName.toLocaleLowerCase();
                    if (!searchWords.every(word => normalizedName.includes(word))) return;
                    const key = groupKey(speakerName);
                    if (!speakerGroups.has(key)) {
                        speakerGroups.set(key, { name: speakerName, tracks: [] });
                    }
            });

            const countItem = document.createElement('li');
                countItem.className = 'speaker-result-count';
                const speakerCount = speakerGroups.size;
                const trackCount = matchingTracks.size;
                countItem.textContent = `${speakerCount} ${speakerCount === 1 ? 'speaker' : 'speakers'} found across ${trackCount} ${trackCount === 1 ? 'track' : 'tracks'}`;
            resultList.appendChild(countItem);

            speakerGroups.forEach(function (group) {
                    const groupItem = document.createElement('li');
                    groupItem.className = 'speaker-search-group';

                    const heading = document.createElement('h2');
                    heading.className = 'speaker-search-group__name';
                    appendSpeakerName(heading, group.name);
                    groupItem.appendChild(heading);

                    if (group.tracks.length) {
                        const trackList = document.createElement('ul');
                        trackList.className = 'speaker-search-group__tracks';
                        group.tracks.forEach(function (doc) {
                            const trackItem = document.createElement('li');
                            const trackLink = document.createElement('a');
                            trackLink.href = trackUrl(doc.Album_Slug, doc.Track_Slug);
                            trackLink.textContent = doc.Track_Title;
                            trackItem.appendChild(trackLink);

                            const albumMeta = document.createElement('span');
                            albumMeta.className = 'speaker-search-group__album';
                            const album = document.createElement('span');
                            album.textContent = doc.Album;
                            albumMeta.appendChild(album);

                            const albumImage = document.createElement('img');
                            albumImage.src = `${BASE_URL}/assets/img/albums/${doc.Album_Picture}`;
                            albumImage.alt = '';
                            albumImage.width = 32;
                            albumImage.height = 32;
                            albumImage.loading = 'lazy';
                            albumMeta.appendChild(albumImage);

                            trackItem.appendChild(albumMeta);
                            trackList.appendChild(trackItem);
                        });
                        groupItem.appendChild(trackList);
                    } else {
                        const emptyMessage = document.createElement('p');
                        emptyMessage.className = 'speaker-search-group__empty';
                        emptyMessage.textContent = 'No cataloged tracks yet.';
                        groupItem.appendChild(emptyMessage);
                    }
                    resultList.appendChild(groupItem);
            });
            countItem.textContent += ` (${Math.round(performance.now() - searchStartedAt)} ms)`;
        });

        function appendTaxonomyValueList(container, values, query) {
            const valueList = document.createElement('ul');
            valueList.className = 'taxonomy-values';
            values.forEach(function (value) {
                const item = document.createElement('li');
                item.textContent = value;
                if (value.toLowerCase().includes(query)) item.classList.add('is-match');
                valueList.appendChild(item);
            });
            container.appendChild(valueList);
        }

        function renderTaxonomySearch(input, docs, field, singularLabel) {
            const searchStartedAt = performance.now();
            const query = input.value.trim().toLowerCase();
            const resultList = document.querySelector(`#${field.toLowerCase()}-search-results`);
            const catalog = document.querySelector('.taxonomy-catalog');
            resultList.replaceChildren();
            if (!query) {
                if (catalog) catalog.hidden = false;
                return;
            }

            const matches = docs.filter(function (doc) {
                return doc[field].some(value => value.toLowerCase().includes(query));
            });
            if (catalog) catalog.hidden = matches.length > 0;

            const groupedMatches = new Map();
            matches.forEach(function (doc) {
                const albumKey = doc.Album_Slug || doc.Album;
                if (!groupedMatches.has(albumKey)) {
                    groupedMatches.set(albumKey, {
                        album: doc,
                        tracks: []
                    });
                }
                groupedMatches.get(albumKey).tracks.push(doc);
            });

            const countItem = document.createElement('li');
            countItem.className = 'taxonomy-result-count';
            countItem.textContent = `${matches.length} ${matches.length === 1 ? 'track' : 'tracks'} found across ${groupedMatches.size} ${groupedMatches.size === 1 ? 'album' : 'albums'}`;
            resultList.appendChild(countItem);

            groupedMatches.forEach(function (group) {
                const albumDoc = group.album;
                const albumItem = document.createElement('li');
                albumItem.className = 'taxonomy-search-album';

                const cover = document.createElement('img');
                cover.src = `${BASE_URL}/assets/img/albums/${albumDoc.Album_Picture}`;
                cover.alt = '';
                cover.width = 56;
                cover.height = 56;
                cover.loading = 'lazy';
                albumItem.appendChild(cover);

                const albumContent = document.createElement('div');
                const albumTitle = document.createElement('a');
                albumTitle.className = 'taxonomy-result-album-title';
                albumTitle.href = `${BASE_URL}/albums/${encodeURIComponent(albumDoc.Album_Slug)}/`;
                albumTitle.textContent = `${albumDoc.Album} (${albumDoc.Album_Year})`;
                albumContent.appendChild(albumTitle);

                const trackList = document.createElement('ul');
                trackList.className = 'taxonomy-result-tracks';
                group.tracks.forEach(function (doc) {
                    const trackItem = document.createElement('li');
                    trackItem.className = 'taxonomy-search-result';

                    const title = document.createElement('a');
                    title.className = 'taxonomy-result-title';
                    title.href = trackUrl(doc.Album_Slug, doc.Track_Slug);
                    title.textContent = `Track ${doc.Track_Number}: ${doc.Track_Title}`;
                    trackItem.appendChild(title);

                    const meta = document.createElement('p');
                    meta.className = 'taxonomy-result-meta';
                    meta.textContent = `${doc[field].length} ${doc[field].length === 1 ? singularLabel : field.toLowerCase()}`;
                    trackItem.appendChild(meta);

                    appendTaxonomyValueList(trackItem, doc[field], query);
                    trackList.appendChild(trackItem);
                });
                albumContent.appendChild(trackList);
                albumItem.appendChild(albumContent);
                resultList.appendChild(albumItem);
            });
            countItem.textContent += ` (${Math.round(performance.now() - searchStartedAt)} ms)`;
        }

        // Set up the alias and establishment search inputs (delegated).
        document.addEventListener('input', function (e) {
            if (e.target.matches('#aliases-search-input')) {
                renderTaxonomySearch(e.target, trackAliasDocs, 'Aliases', 'alias');
            } else if (e.target.matches('#establishments-search-input')) {
                renderTaxonomySearch(e.target, trackEstablishmentDocs, 'Establishments', 'establishment');
            }
        });

        // Cache the Alex Trebek count so the docfind search only runs once ever.
        let _cachedAlexCount = null;

        async function onDomContentLoaded() {
            // Only do Alex-related work when on the Alex Trebek page.
            const alexCountSpan = document.querySelector('#alex-count-span');
            const alexTracksSpan = document.querySelector('#alex-tracks-span');
            if (!alexCountSpan && !alexTracksSpan) return;

            try {
                if (alexCountSpan) {
                    if (_cachedAlexCount === null) {
                        _cachedAlexCount = await getNumberOfTracksThatAlexTrebekIsIn();
                    }
                    alexCountSpan.textContent = _cachedAlexCount;
                }
                await yieldToMain();
                await runSpeakerSearchForAlexTrebek();
            } catch (error) {
                console.error('Alex Trebek speaker search failed:', error);
                if (alexCountSpan) alexCountSpan.textContent = 'Unavailable';
                if (alexTracksSpan) alexTracksSpan.textContent = 'Speaker search could not be loaded.';
            }
        }
        
        if (document.readyState === 'loading') {
            document.addEventListener('DOMContentLoaded', onDomContentLoaded);
        } else {
            // DOM already loaded, so run it now
            onDomContentLoaded();
        }

        // Function to create a unique key
        function createKey(albumTitle, trackTitle, speaker) {
            return `${albumTitle}-${trackTitle}-${speaker}`;
        }

        // Expose so the module-level soft-nav listener can call it after async work is done
        window._wtOnDomContentLoaded = onDomContentLoaded;

        callback(true);

    } catch (error) {
        console.error('Error in main function:', error);
        window.searchLoadError = error;
        callback(false);
    }
}

// Execute this program

// Disable all search inputs on page load
document.querySelectorAll('#subtitles-search-input, #speakers-search-input, #aliases-search-input, #establishments-search-input')
    .forEach(input => input && (input.disabled = true));

// Call the generalized function after data is loaded
main(function(dataReady) {
        if (dataReady) {
                dataLoaded = dataReady;
                // Enable all search inputs
                document.querySelectorAll('#subtitles-search-input, #speakers-search-input, #aliases-search-input, #establishments-search-input')
                    .forEach(input => input && (input.disabled = false));
                handleSearchParameter();
        }
});

// Re-run page-specific UI after soft-nav swaps the DOM.
// Registered here at module level (not inside async main()) so it is always
// active regardless of how long main() takes to finish.
document.addEventListener('soft-nav', function () {
    if (window.dataLoaded) {
        document.querySelectorAll('#subtitles-search-input, #speakers-search-input, #aliases-search-input, #establishments-search-input')
            .forEach(input => input && (input.disabled = false));
        handleSearchParameter();
    }
    if (typeof window._wtOnDomContentLoaded === 'function') {
        setTimeout(window._wtOnDomContentLoaded, 0);
    }
});
})(); // close IIFE guard — prevents re-execution in the same window context (e.g. after soft-nav)
