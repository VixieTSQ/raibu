import { v } from "convex/values";
import { mutation, query } from "../../_generated/server";
import { createArgs } from "../../dbUtils/args";
import { withServerApiKey } from "../../servers";
import { internal } from "../../_generated/api";
import type { Id } from "../../_generated/dataModel";

const heartbeatTimeoutMilliseconds = 1000 * 45;

// Referenced by raibu-node.
// Double checks that types match in `/raibu-node/raibu-node/src/streams/db.rs` after changing.
export const startStream = mutation(
    withServerApiKey(createArgs({
        privateStreamKey: v.string()
    }), async (ctx, { privateStreamKey, server }) => {
        const stream = await ctx.db.query('streams')
            .withIndex(
                "by_private_stream_key",
                (q) => q.eq('privateStreamKey', privateStreamKey)
            )
            .unique();

        const notFoundError = {
            status: "error" as const,
            error: "Stream does not exist" as const
        };

        if (stream === null) return notFoundError;

        const user = await ctx.db.get(stream.userId);
        if (user === null) return notFoundError;

        const customer = await ctx.db.query('customers')
            .withIndex('by_user_id', (q) => q.eq('userId', user._id))
            .unique();
        if (customer === null) return notFoundError;

        const subscription = await ctx.db.query('subscriptions')
            .withIndex('by_customer_id', (q) => q.eq('customerId', customer._id))
            .unique();
        if (subscription === null) return notFoundError;

        const numberOfExistingActiveStreams = (
            await Promise.all(
                (
                    await ctx.db.query('streams')
                        .withIndex('by_user_id', (q) => q.eq('userId', user._id))
                        .collect()
                )
                    .map((stream) => ctx.db.query('activeStreams')
                        .withIndex('by_stream_id', (q) => q.eq('streamId', stream._id))
                        .unique())
            )
        ).filter((activeStream) => activeStream !== null).length;
        if (numberOfExistingActiveStreams >= subscription.plan.maxConcurrentStreams) return {
            status: "error" as const,
            error: "Too many concurrent streams" as const
        };


        {
            const activeStream = await ctx.db.query("activeStreams")
                .withIndex('by_stream_id', (q) => q.eq('streamId', stream._id))
                .unique();

            if (activeStream !== null) return {
                status: "error" as const,
                error: "Stream is already active" as const
            };
        }


        {
            const lastHeartbeatTimestamp = BigInt(Date.now());

            const id = await ctx.db.insert('activeStreams', {
                streamId: stream._id,
                heartbeat: {
                    lastHeartbeatTimestamp
                },
                server: server._id,
                isReady: false
            });

            const expireFunctionId: Id<"_scheduled_functions"> = await ctx.scheduler.runAfter(
                heartbeatTimeoutMilliseconds,
                internal.utilFunctions.deleteRow,
                { rowId: id }
            );
            await ctx.db.patch(id, {
                heartbeat: {
                    expireFunction: expireFunctionId,
                    lastHeartbeatTimestamp
                }
            });

            return {
                status: "success" as const,
                publicStreamKey: stream.publicStreamKey,
                activeStreamId: id,
                capabilities: {
                    maxConcurrentViewers: subscription.plan.maxConcurrentViewers,
                    maxBitrate: subscription.plan.maxBitrate
                }
            };
        }
    })
);

// Referenced by raibu-node.
// Double checks that types match in `/raibu-node/raibu-node/src/streams/db.rs` after changing.
export const setStreamReady = mutation(
    withServerApiKey(createArgs({
        activeStreamId: v.id('activeStreams')
    }), async (ctx, { activeStreamId }) => {
        const activeStream = await ctx.db.get(activeStreamId);
        if (activeStream === null) return {
            status: "error" as const,
            error: "Stream does not exist" as const
        };

        if (activeStream.isReady) {
            console.warn("Tried to set stream ready while it's already ready")
        } else {
            await ctx.db.patch(activeStream._id, {
                isReady: true
            });
        }

        return {
            status: "success" as const
        };
    })
);

// Referenced by raibu-node.
// Double checks that types match in `/raibu-node/raibu-node/src/streams/db.rs` after changing.
export const heartbeatStream = mutation(
    withServerApiKey(createArgs({
        activeStreamId: v.id('activeStreams')
    }), async (ctx, { activeStreamId }) => {
        const activeStream = await ctx.db.get(activeStreamId);
        if (activeStream === null) return {
            status: "error" as const,
            error: "Stream does not exist" as const
        };

        if (activeStream.heartbeat.expireFunction !== undefined)
            await ctx.scheduler.cancel(activeStream.heartbeat.expireFunction);

        const expireFunctionId = await ctx.scheduler.runAfter(
            heartbeatTimeoutMilliseconds,
            internal.utilFunctions.deleteRow,
            { rowId: activeStream._id }
        );
        await ctx.db.patch(activeStream._id, {
            heartbeat: {
                expireFunction: expireFunctionId,
                lastHeartbeatTimestamp: BigInt(Date.now())
            }
        });

        return {
            status: "success" as const
        };
    })
);

// Referenced by raibu-node.
// Double checks that types match in `/raibu-node/raibu-node/src/streams/db.rs` after changing.
export const stopStream = mutation(
    withServerApiKey(createArgs({
        activeStreamId: v.id('activeStreams')
    }), async (ctx, { activeStreamId }) => {
        const activeStream = await ctx.db.get(activeStreamId);
        if (activeStream === null) return {
            status: "error" as const,
            error: "Stream does not exist" as const
        };

        await ctx.db.delete(activeStream._id);

        return {
            status: "success" as const
        };
    })
);

// Referenced by raibu-node.
// Double checks that types match in `/raibu-node/raibu-node/src/streams/db.rs` after changing.
export const getStream = query(
    withServerApiKey(createArgs({
        activeStreamId: v.id("activeStreams")
    }), async (ctx, { activeStreamId }) => {
        const activeStream = await ctx.db.get(activeStreamId);
        if (activeStream === null) return null;

        const stream = await ctx.db.get(activeStream.streamId);
        if (stream === null) return null;

        const user = await ctx.db.get(stream.userId);
        if (user === null) return null;

        const customer = await ctx.db.query('customers')
            .withIndex('by_user_id', (q) => q.eq('userId', user._id))
            .unique();
        if (customer === null) return null;

        const subscription = await ctx.db.query('subscriptions')
            .withIndex('by_customer_id', (q) => q.eq('customerId', customer._id))
            .unique();
        if (subscription === null) return null;

        return {
            publicStreamKey: stream.publicStreamKey,
            capabilities: {
                maxConcurrentViewers: subscription.plan.maxConcurrentViewers,
                maxBitrate: subscription.plan.maxBitrate
            },
            currentStream: activeStream === null ? null : activeStream._id
        }
    })
);