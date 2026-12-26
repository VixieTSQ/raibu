import { dev } from "$app/environment";
import type { Stream } from "../../../convex/user/stream";

export const getRtmpPublishUrl = (
    domain: string,
) => `rtmp://${domain}/`;

export const getRtmpPlaybackUrl = (
    domain: string,
) => `rtmp://${domain}/`;

export const getRtspPlaybackUrl = (
    domain: string,
) => `rtsp://${domain}/`;

export const getHlsMasterPlaybackUrl = (
    domain: string,
    stream: Stream
) => dev ? `http://${domain}/${stream.publicStreamKey}/master.m3u8` : `https://${domain}/${stream.publicStreamKey}/master.m3u8`;

export const getHlsVideoPlaybackUrl = (
    domain: string,
    stream: Stream
) => dev ? `http://${domain}/${stream.publicStreamKey}/video.m3u8` : `https://${domain}/${stream.publicStreamKey}/video.m3u8`;
