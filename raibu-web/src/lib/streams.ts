import type { Stream } from "../convex/user/stream";

export const getNewStreamName = (existingStreams: { name: string }[]) => {
    let currentNumber = 0;

    do {
        for (const stream of existingStreams) {
            const name = currentNumber === 0 ?
                `My Stream` :
                `My Stream ${currentNumber + 1}`

            if (stream.name === name) {
                currentNumber += 1;

                continue
            }
        }
    } while (false);

    return currentNumber === 0 ?
        `My Stream` :
        `My Stream ${currentNumber + 1}`;
};

export const getHlsPlaybackUrl = (
    domain: string,
    stream: Stream
) => `http://${domain}/${stream.publicStreamKey}/master.m3u8`;
// TODO: Is actually https://${domain}/${stream.publicStreamKey}/master.m3u8