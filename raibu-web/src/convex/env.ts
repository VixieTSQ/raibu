import { z, ZodType } from "zod/v4";
import { presets as planPresets } from '../lib/plan';

const createVariableGetter = <O>(name: string, validator: ZodType<O>) => () => {
    const envVariable = process.env[name];

    const result = validator.safeParse(envVariable);
    if (result.success) {
        return result.data;
    } else {
        console.error(`Error while getting environment variable ${name}`);

        throw result.error;
    }
}

export const getIsDev = createVariableGetter('RAIBU_IS_DEV', z.stringbool())
export const getStripeWebhookSecret = createVariableGetter('RAIBU_STRIPE_WEBHOOK_SECRET', z.string())
export const getAdminPassword = createVariableGetter('RAIBU_ADMIN_PASS', z.string())
export const getTurnstileSecret = createVariableGetter('RAIBU_TURNSTILE_SECRET', z.string())
export const getEmail = createVariableGetter('RAIBU_EMAIL', z.stringbool())
export const getWebsiteUrl = createVariableGetter('PUBLIC_RAIBU_URL', z.string())
export const getStripePrivateKey = createVariableGetter('RAIBU_STRIPE_PRIVATE_KEY', z.string())

type Products = {
    [Key in Exclude<
        keyof typeof planPresets,
        keyof any[]
    > as (typeof planPresets)[Key]['name']]: () => string;
} & { Custom: () => string };
export const products = planPresets.reduce<Products>(
    (getters, preset) => {
        getters[preset.name] = createVariableGetter(`RAIBU_STRIPE_PRODUCT_${preset.name.toUpperCase().replaceAll(' ', '_')}`, z.string());

        return getters;
    },
    {
        Custom: createVariableGetter('RAIBU_STRIPE_PRODUCT_CUSTOM', z.string())
    } as Products
);