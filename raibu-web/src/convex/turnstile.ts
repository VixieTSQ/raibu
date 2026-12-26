import z from "zod/v4";
import { getTurnstileSecret } from "./env";

const siteVerifyEndpoint = "https://challenges.cloudflare.com/turnstile/v0/siteverify";

export const getTurnstileResult = async (captchaToken: string) => {
    const response = await fetch(siteVerifyEndpoint, {
        method: 'POST',
        credentials: 'omit',
        headers: {
            'Content-Type': 'application/json'
        },
        body: JSON.stringify({
            response: captchaToken,
            secret: getTurnstileSecret(),
        })
    });
    const data = await response.json();

    const { success } = z.object({ success: z.boolean() }).parse(data);

    return success;
};