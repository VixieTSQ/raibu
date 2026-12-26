import { internalAction, internalMutation, query } from '../_generated/server';
import { type ObjectType, v } from 'convex/values';
import { baseDatabaseMod, baseActionMod, type ReaderCtx } from '../dbUtils';
import { createArgs } from '../dbUtils/args';
import { internal } from '../_generated/api';
import { countrySchema } from './schema';
import { assert } from '../utils';
import { withUser } from '../user/session';
import { address } from '../../lib/components/form/schemas';
import z from 'zod/v4';

const graphqlEndpoint = 'https://atlas.shopifysvc.com/graphql';

const countriesQuery = `
query countries($locale: SupportedLocale!) {
  countries(locale: $locale) {
    name
    code
    continent
    phoneNumberPrefix
    autocompletionField
    provinceKey
    labels {
      address1
      address2
      city
      company
      country
      firstName
      lastName
      phone
      postalCode
      zone
    }
    optionalLabels {
      address2
    }
    formatting {
      edit
      show
    }
    zones {
      name
      code
    }
  }
}`;

export const refreshLayouts = internalAction(
	baseActionMod(createArgs({}), async (ctx) => {
		const response = await fetch(graphqlEndpoint, {
			method: 'POST',
			headers: {
				'Content-Type': 'application/json',
				'Access-Control-Allow-Origin': '*'
			},
			body: JSON.stringify({
				query: countriesQuery,
				operationName: 'countries',
				variables: {
					locale: 'EN',
					includeHiddenZones: false
				}
			})
		});

		const countries = (await response.json()).data.countries;

		await ctx.runMutation(internal.countryAddressLayouts.index.setLayouts, { countries });
	})
);

export const setLayouts = internalMutation(
	baseDatabaseMod(
		createArgs({
			countries: v.array(countrySchema)
		}),
		async (ctx, { countries }) => {
			const old = await ctx.db.query('countryAddressLayouts').unique();

			if (old === null) {
				await ctx.db.insert('countryAddressLayouts', { countries });
			} else {
				await ctx.db.replace(old._id, { countries });
			}
		}
	)
);

export const layouts = query(
	withUser(createArgs({}), (ctx) => {
		return getLayouts(ctx);
	})
);

export const getLayouts = async (ctx: ReaderCtx) => {
	const layouts = await ctx.db.query('countryAddressLayouts').unique();
	assert(layouts !== null);

	return layouts.countries;
};

export const baseAddressSchema = {
	country: v.string(),
	address1: v.string(),
	address2: v.optional(v.string()),
	city: v.optional(v.string()),
	zone: v.optional(v.string()),
	postalCode: v.optional(v.string())
};
export const validateAddress = async (
	ctx: ReaderCtx,
	unvalidatedAddress: ObjectType<typeof baseAddressSchema>
) => {
	const addressLayouts = await getLayouts(ctx);
	const addressSchema = address(addressLayouts);

	const result = addressSchema.safeParse(unvalidatedAddress);

	if (result.success) {
		return {
			status: 'success' as const,
			address: result.data
		};
	} else {
		return { status: 'error' as const, error: z.treeifyError(result.error) };
	}
};
