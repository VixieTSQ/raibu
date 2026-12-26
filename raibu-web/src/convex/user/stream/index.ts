import { mutation, query } from "../../_generated/server";
import { createArgs } from "../../dbUtils/args";
import { withSubscription } from "../customer/subscription";
import { withUser } from "../session";
import { ConvexError, v } from "convex/values";
import { generateToken } from "../../utils";
import { getNewStreamName } from '../../../lib/streams';
import type { Doc } from "../../_generated/dataModel";
import type { api } from "../../_generated/api";
import type { FunctionReturnType } from "convex/server";

export type Stream = FunctionReturnType<typeof api.user.stream.index.getStreams>[number];
export const getStreams = query(
    withUser(createArgs({}), async (ctx, { user }) => {
        const streams = await ctx.db.query('streams')
            .withIndex('by_user_id', (q) => q.eq('userId', user._id))
            .collect();

        return await Promise.all(streams.map(async (stream) => {
            const activeStream = await ctx.db.query("activeStreams")
                .withIndex("by_stream_id", (q) => q.eq('streamId', stream._id))
                .unique();

            return {
                _id: stream._id,
                name: stream.name,
                publicStreamKey: stream.publicStreamKey,
                privateStreamKey: stream.privateStreamKey,
                current: activeStream === null ? null : {
                    server: activeStream.server,
                    isReady: activeStream.isReady
                }
            };
        }));
    })
);

export const createStream = mutation(
    withSubscription(createArgs({}), async (ctx, { user, subscription }) => {
        const existingStreams = await ctx.db.query('streams')
            .withIndex('by_user_id', (q) => q.eq('userId', user._id))
            .collect();

        if (subscription.plan.maxConcurrentStreams <= existingStreams.length) {
            throw new ConvexError("You have too many streams already");
        }

        await ctx.db.insert('streams', {
            name: getNewStreamName(existingStreams),
            userId: user._id,
            publicStreamKey: generateToken(),
            privateStreamKey: generateToken()
        });
    })
);
export const patchStream = mutation(
    withSubscription(createArgs({
        streamId: v.id("streams"),
        name: v.optional(v.string()), // min 1
        rerollPrivateKey: v.optional(v.literal(true)),
        rerollPublicKey: v.optional(v.literal(true))
    }), async (ctx, { user, streamId, name, rerollPrivateKey = false, rerollPublicKey = false }) => {
        const stream = await ctx.db.get(streamId);
        if (stream === null || stream.userId !== user._id)
            throw new ConvexError('Stream does not exist');

        if (name === '')
            throw new ConvexError('Name cannot be empty');

        let patch: Partial<Doc<'streams'>> = {};

        if (name !== undefined) patch = { name };
        if (rerollPrivateKey) patch = { ...patch, privateStreamKey: generateToken() };
        if (rerollPublicKey) {
            const maybeActive = await ctx.db.query('activeStreams')
                .withIndex("by_stream_id", (q) => q.eq("streamId", stream._id))
                .unique();
            if (maybeActive !== null)
                await ctx.db.delete(maybeActive._id);

            patch = { ...patch, publicStreamKey: generateToken() };
        }

        await ctx.db.patch(stream._id, patch);
    })
);
export const deleteStream = mutation(
    withUser(createArgs({
        streamId: v.id('streams')
    }), async (ctx, { user, streamId }) => {
        const stream = await ctx.db.get(streamId);
        if (stream === null || stream.userId !== user._id)
            throw new ConvexError('Stream does not exist');

        await ctx.db.delete(stream._id);
    })
);

export const forceStopStream = mutation(
    withUser(createArgs({
        streamId: v.id('streams')
    }), async (ctx, { user, streamId }) => {
        const stream = await ctx.db.get(streamId);
        if (stream === null || stream.userId !== user._id)
            throw new ConvexError('Stream does not exist');

        const activeStream = await ctx.db.query('activeStreams')
            .withIndex("by_stream_id", (q) => q.eq("streamId", stream._id))
            .unique();
        if (activeStream === null)
            throw new ConvexError('Stream is not online');

        await ctx.db.delete(activeStream._id);
    })
);
