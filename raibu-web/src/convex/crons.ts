import { cronJobs } from 'convex/server';
import { internal } from './_generated/api';

const crons = cronJobs();

crons.interval(
	'Refresh country address layouts',
	{ hours: 24 },
	internal.countryAddressLayouts.index.refreshLayouts,
	{}
);

crons.interval(
	"Remove old emails from the resend component",
	{ hours: 1 },
	internal.email.index.cleanupResend
);

export default crons;
