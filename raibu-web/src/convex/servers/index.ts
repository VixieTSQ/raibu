import { ConvexError, v, type VString } from 'convex/values';
import { mutation, type MutationCtx, query, type QueryCtx } from '../_generated/server';
import { generateToken, hashToken, succeed } from '../utils';
import type { MaybePromise } from '../utils';
import { baseDatabaseMod } from '../dbUtils';
import {
	createArgs,
	createZodArgs,
	type FunctionArgs,
	type FunctionArgsOutput,
	type FunctionArgsOverwriteConvex
} from '../dbUtils/args';
import { withUser } from '../user/session';
import type { BetterOmit, Expand } from 'convex-helpers';
import { z } from 'zod/v4';
import type { Doc } from '../_generated/dataModel';
import { overwrite, type Overwrite } from '../dbUtils/overwrite';
import { zid } from '../dbUtils/zodToConvex';
import type { api } from "../_generated/api";
import type { FunctionReturnType } from "convex/server";

export const withServerApiKey = <
	Ctx extends QueryCtx | MutationCtx,
	ArgsValidator extends FunctionArgs<any, any>,
	ReturnValue
>(
	args: ArgsValidator,
	handler: (
		ctx: Expand<BetterOmit<Ctx, 'auth'>>,
		args: Overwrite<
			FunctionArgsOutput<FunctionArgsOverwriteConvex<ArgsValidator, { apiKey: VString }>>,
			{ server: Doc<'servers'> }
		>
	) => MaybePromise<ReturnValue>
) =>
	baseDatabaseMod<
		Ctx,
		FunctionArgsOverwriteConvex<ArgsValidator, { apiKey: VString }>,
		ReturnValue
	>(args.overwriteConvex({ apiKey: v.string() }), async (ctx, args) => {
		const hashedApiKey = hashToken(args.apiKey);

		const server = await ctx.db
			.query('servers')
			.withIndex('by_hashed_api_key', (q) => q.eq('hashedApiKey', hashedApiKey))
			.unique();

		if (server === null) {
			throw new ConvexError('Authentication error');
		}

		return await handler(ctx, overwrite(args, { server }));
	});

export const createServer = mutation(
	withUser(
		createZodArgs({
			domain: z.string().min(1),

			latitude: z.number(),
			longitude: z.number(),
			locationName: z.string().min(1)
		}),
		async (ctx, { domain, latitude, longitude, locationName }) => {
			{
				const existingServer = await ctx.db.query("servers")
					.withIndex("by_domain", (q) => q.eq('domain', domain))
					.unique();

				if (existingServer !== null) return {
					errors: [],
					properties: {
						domain: { errors: ["Domain must be unique"] }
					}
				};
			}

			const key = generateToken();
			const hashedApiKey = hashToken(key);

			const serverId = await ctx.db.insert('servers', { domain, hashedApiKey, latitude, longitude, locationName });

			return succeed({ key, serverId });
		},
		{ isAdmin: 'required' }
	)
);

export const patchServer = mutation(
	withUser(
		createZodArgs({
			serverId: zid('servers'),

			domain: z.optional(z.string().min(1)),

			latitude: z.optional(z.number()),
			longitude: z.optional(z.number()),
			locationName: z.optional(z.string().min(1))
		}),
		async (ctx, { serverId, domain, latitude, longitude, locationName }) => {
			const server = await ctx.db.get(serverId);
			if (server === null) throw new ConvexError('Server does not exist');

			if (domain !== undefined) {
				const maybeExistingServer = await ctx.db.query("servers")
					.withIndex("by_domain", (q) => q.eq('domain', domain))
					.unique();

				if (maybeExistingServer !== null && maybeExistingServer._id !== server._id) {
					return {
						errors: [],
						properties: {
							domain: { errors: ["Domain must be unique"] }
						}
					};
				}
			}

			await ctx.db.patch(server._id, {
				domain: domain ?? server.domain,
				latitude: latitude ?? server.latitude,
				longitude: longitude ?? server.longitude,
				locationName: locationName ?? server.locationName
			});
		},
		{ isAdmin: 'required' }
	)
);

export const deleteServer = mutation(
	withUser(
		createArgs({
			serverId: v.id('servers')
		}),
		async (ctx, { serverId }) => {
			const server = await ctx.db.get(serverId);
			if (server === null) throw new ConvexError('Server does not exist');

			await ctx.db.delete(server._id);
		},
		{ isAdmin: 'required' }
	)
);

export const rerollServerApiKey = mutation(
	withUser(
		createArgs({
			serverId: v.id('servers')
		}),
		async (ctx, { serverId }) => {
			const server = await ctx.db.get(serverId);
			if (server === null) throw new ConvexError('Key does not exist');

			const key = generateToken();
			const hashedApiKey = hashToken(key);

			await ctx.db.patch(server._id, {
				hashedApiKey
			});

			return key;
		},
		{ isAdmin: 'required' }
	)
);

export type Server = FunctionReturnType<typeof api.servers.index.getServers>[number];
export const getServers = query(
	baseDatabaseMod(
		createArgs({}),
		async (ctx) => {
			return (await ctx.db.query("servers").collect()).map((server) => ({
				_id: server._id,
				domain: server.domain,
				latitude: server.latitude,
				longitude: server.longitude,
				locationName: server.locationName
			}));
		}
	)
);

// Referenced by raibu-node.
// Double checks that types match in `/raibu-node/raibu-node/src/streams/db.rs` after changing.
export const getServer = query(
	baseDatabaseMod(
		createArgs({
			apiKey: v.string()
		}),
		async (ctx, { apiKey }) => {
			const hashedApiKey = hashToken(apiKey);

			const server = await ctx.db
				.query('servers')
				.withIndex('by_hashed_api_key', (q) => q.eq('hashedApiKey', hashedApiKey))
				.unique();
			if (server === null) return null;

			return {
				domain: server.domain
			};
		}
	)
);