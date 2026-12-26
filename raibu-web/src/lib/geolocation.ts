import { brandedString } from "convex-helpers/validators";
import type { Infer } from "convex/values";
import { joseAlgorithmHS256, createJWTSignatureMessage, encodeJWT, parseJWT, JWSRegisteredHeaders, JWTRegisteredClaims } from "@oslojs/jwt";
import { assert, minuteMilliseconds } from "../convex/utils";
import type { Id } from "../convex/_generated/dataModel";
import { encodeBase64, decodeBase64 } from "@oslojs/encoding";

type Geolocation = {
    countryCode: string,
    regionCode: string,
    city: string
};
export type GeolocationWithoutSession = Geolocation & {
    sessionId?: undefined,
}
export type GeolocationWithSession = Geolocation & {
    sessionId: Id<'sessions'>
}

export const geolocationWithoutSessionJwt = brandedString('geolocationWithoutSessionJwt');
export type GeolocationWithoutSessionJwt = Infer<typeof geolocationWithoutSessionJwt>;

export const geolocationWithSessionJwt = brandedString('geolocationWithSessionJwt');
export type GeolocationWithSessionJwt = Infer<typeof geolocationWithSessionJwt>;

export const generateKey = async () => {
    const key = await crypto.subtle.generateKey(
        {
            name: "HMAC",
            hash: "SHA-256"
        },
        true,
        ['sign', "verify"]
    );

    return encodeBase64(
        new Uint8Array(await crypto.subtle.exportKey("raw", key))
    );
}

const decodeKey = (key: string) => {
    return crypto.subtle.importKey(
        "raw",
        Uint8Array.from(decodeBase64(key)).buffer,
        {
            name: "HMAC",
            hash: "SHA-256"
        },
        false,
        ["sign", "verify"]
    );
}

const expirySeconds = (minuteMilliseconds * 5) / 1000;
export async function signGeolocationData(data: GeolocationWithSession, key: string): Promise<GeolocationWithSessionJwt>;
export async function signGeolocationData(data: GeolocationWithoutSession, key: string): Promise<GeolocationWithoutSessionJwt>;
export async function signGeolocationData(data: GeolocationWithSession | GeolocationWithoutSession, key: string): Promise<GeolocationWithoutSessionJwt | GeolocationWithSessionJwt> {
    const header = JSON.stringify({
        alg: joseAlgorithmHS256,
        typ: "JWT"
    });
    const payload = JSON.stringify({
        exp: Math.floor((Date.now() / 1000) + expirySeconds),
        ...data
    });

    const signatureBuffer = await crypto.subtle.sign(
        "HMAC",
        await decodeKey(key),
        new Uint8Array(createJWTSignatureMessage(header, payload)).buffer
    );
    const jwt = encodeJWT(header, payload, new Uint8Array(signatureBuffer));

    return jwt satisfies string as GeolocationWithoutSessionJwt | GeolocationWithSessionJwt;
};

export async function verifyGeolocationJwt(jwt: GeolocationWithSessionJwt, key: string): Promise<GeolocationWithSession | undefined>
export async function verifyGeolocationJwt(jwt: GeolocationWithoutSessionJwt, key: string): Promise<GeolocationWithoutSession | undefined>
export async function verifyGeolocationJwt(jwt: GeolocationWithoutSessionJwt | GeolocationWithSessionJwt, key: string): Promise<GeolocationWithSession | GeolocationWithoutSession | undefined> {
    const [header, payload, signature, signatureMessage] = parseJWT(jwt);

    {
        const headerParameters = new JWSRegisteredHeaders(header);
        if (headerParameters.algorithm() !== joseAlgorithmHS256) return;

        const validSignature = await crypto.subtle.verify(
            "HMAC",
            await decodeKey(key),
            new Uint8Array(signature).buffer,
            new Uint8Array(signatureMessage).buffer
        );
        if (!validSignature) return;
    }

    {
        const claims = new JWTRegisteredClaims(payload);
        if (!claims.hasExpiration() || !claims.verifyExpiration())
            return;
    }

    {
        const verifiedPayload = payload as GeolocationWithSession | GeolocationWithoutSession;
        return {
            sessionId: verifiedPayload.sessionId,
            countryCode: verifiedPayload.countryCode,
            regionCode: verifiedPayload.regionCode,
            city: verifiedPayload.city
        };
    }
}

export const getGeolocationFromHeaders = (request: Request, dev: boolean) => {
    if (dev) {
        return {
            countryCode: "us",
            regionCode: "co",
            city: "denver"
        };
    } else {
        const countryCode = request.headers.get('X-Vercel-IP-Country');
        const regionCode = request.headers.get('X-Vercel-IP-Country-Region');
        const city = request.headers.get('X-Vercel-IP-City');
        assert(countryCode !== null && regionCode !== null && city !== null);

        return {
            countryCode,
            regionCode,
            city
        };
    }
};