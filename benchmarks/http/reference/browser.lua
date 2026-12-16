-- wrk request generator for the edge HTTPS benchmark.
--
-- Every request carries a browser-sized header set: the shape and rough size of
-- what Chrome sends for a subresource on a first-party page, with identity
-- encoding because the benchmark measures no compression.
--
-- Usage (the runner does this):
--   wrk -t8 -c512 -d10 --latency -s browser.lua <url> <mode>
-- where <mode> is "keepalive" or "close". In "close" mode every request asks
-- the server to close the connection, so each request costs a fresh TCP
-- connection and a full TLS 1.3 handshake.

local mode = "keepalive"

local function build_headers()
    return {
        ["Host"] = "localhost",
        ["User-Agent"] = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36",
        ["Accept"] = "text/html,application/xhtml+xml,application/xml;q=0.9,image/avif,image/webp,image/apng,*/*;q=0.8",
        ["Accept-Language"] = "en-US,en;q=0.9",
        ["Accept-Encoding"] = "identity",
        ["Referer"] = "https://localhost/index.html",
        ["Cookie"] = "session=8f2b1c4e7a9d0f3b5e6c1a2d4f7b8e9c; theme=dark; consent=1; visitor=2f6d1a8c4b7e9f0a3c5d7e1b9f2a4c6e",
        ["Sec-Fetch-Dest"] = "script",
        ["Sec-Fetch-Mode"] = "no-cors",
        ["Sec-Fetch-Site"] = "same-origin",
        ["Upgrade-Insecure-Requests"] = "1",
        ["sec-ch-ua"] = "\"Chromium\";v=\"131\", \"Not_A Brand\";v=\"24\"",
        ["sec-ch-ua-mobile"] = "?0",
        ["sec-ch-ua-platform"] = "\"Linux\"",
    }
end

function init(args)
    -- args[0] is the URL wrk was given; args[1] is the mode.
    if args[1] then
        mode = args[1]
    end

    local headers = build_headers()
    if mode == "close" then
        headers["Connection"] = "close"
    end

    wrk.headers = headers
    wrk.body = nil
    wrk.method = "GET"

    -- Build the request once and hand the same string back every time. Calling
    -- wrk.format per request re-serialises the whole header table inside the
    -- Lua interpreter, which costs more than the request itself and makes the
    -- generator, not the server, the limit at high rates.
    local req = wrk.format(nil, nil, headers, nil)
    wrk.request = function()
        return req
    end

    request_size = string.len(req)
end

function summary()
    io.write(string.format("  Request bytes: %d\n", request_size))
end
