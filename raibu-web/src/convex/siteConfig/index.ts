import { type Infer, v } from 'convex/values';
import { baseActionMod, baseDatabaseMod, type ReaderCtx, type WriterCtx } from '../dbUtils';
import { withUser } from '../user/session';
import { createArgs } from '../dbUtils/args';
import { internalAction, internalMutation, mutation, query } from '../_generated/server';
import { nullable } from 'convex-helpers/validators';
import { schema } from './schema';
import { generateKey } from '../../lib/geolocation';
import { internal } from '../_generated/api';

const deleteInsertOrReplace = async <Option extends Infer<typeof schema>['option']>(
	ctx: WriterCtx,
	option: Option,
	to: Extract<Infer<typeof schema>, { option: Option }> | null
) => {
	const config = await ctx.db
		.query('siteConfigOptions')
		.withIndex('by_option', (q) => q.eq('option', option))
		.unique();

	if (to === null && config !== null) {
		await ctx.db.delete(config._id);
	} else if (to !== null) {
		if (config === null) {
			await ctx.db.insert('siteConfigOptions', to);
		} else {
			await ctx.db.patch(config._id, to);
		}
	}
};
const makeOptionGetter = <Option extends Infer<typeof schema>['option']>(option: Option) => {
	const getter = async (
		ctx: ReaderCtx
	): Promise<Omit<Extract<Infer<typeof schema>, { option: Option }>, "option"> | null> => {
		const result = await ctx.db
			.query('siteConfigOptions')
			.withIndex('by_option', (q) => q.eq('option', option))
			.unique();
		if (result === null) return null;

		const { _id: __id, _creationTime: __creationTime, option: _option, ...filtered } = result;
		return filtered as any;
	};

	return [getter, query(baseDatabaseMod(createArgs({}), async (ctx) => ({ option: await getter(ctx) })))] as const;
};

export const [getSignupDisabledMessage, signupDisabledMessage] = makeOptionGetter('disableSignup');
export const [getTopAlertMessage, topAlertMessage] = makeOptionGetter('topAlert');
export const [getWebJwtKey] = makeOptionGetter('webJwtKey');

export const setSignupDisabledMessage = mutation(
	withUser(
		createArgs({
			value: nullable(v.string())
		}),
		async (ctx, { value }) => {
			await deleteInsertOrReplace(
				ctx,
				'disableSignup',
				value === null
					? null
					: {
						option: 'disableSignup',
						message: value
					}
			);
		},
		{ isAdmin: 'required' }
	)
);

export const setTopAlertMessage = mutation(
	withUser(
		createArgs({
			value: nullable(v.string())
		}),
		async (ctx, { value }) => {
			await deleteInsertOrReplace(
				ctx,
				'topAlert',
				value === null
					? null
					: {
						option: 'topAlert',
						message: value,
						alertId: crypto.randomUUID()
					}
			);
		},
		{ isAdmin: 'required' }
	)
);

export const rerollWebJwtKey = internalAction(
	baseActionMod(
		createArgs({}),
		async (ctx) => {
			await ctx.runMutation(
				internal.siteConfig.index.setWebJwtKey,
				{ webJwtKey: await generateKey() }
			);
		}
	)
);
export const setWebJwtKey = internalMutation(
	baseDatabaseMod(
		createArgs({
			webJwtKey: v.string()
		}),
		async (ctx, { webJwtKey }) => {
			await deleteInsertOrReplace(
				ctx,
				'webJwtKey',
				{
					option: 'webJwtKey',
					webJwtKey
				}
			);
		}
	)
);