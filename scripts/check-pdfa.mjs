// Validates the PDF/A and PDF/UA files the core writes with veraPDF, the PDF Association's reference validator, which
// shares no code with ours, and checks their structure with qpdf:
//
//  - veraPDF reads the standards each file declares in its XMP packet and validates the file against each one's
//    rules. For PDF/A: pdfa-2b.pdf must declare PDF/A-2b, pdfa-2a.pdf, the tagged fixture, PDF/A-2a, and pdfa-2u.pdf
//    and the three pages in a font of each kind the fixtures lack (CFF, CFF2, variable TrueType) PDF/A-2u, and so must
//    pdfa-2u-ocg.pdf, the fixture with content in optional content groups, pdfa-2u-ruling.pdf, the fixture with
//    graph paper on its sections, pdfa-2u-spot.pdf, the fixture with spot colors, overprint included, and pdfa-2u-svg.pdf, the fixture with an SVG picture. pdfa-<level>-form.pdf, a form with a field of each kind in the
//    document's embedded font, at each level of parts 2 and 3, and pdfa-2u-form-checks.pdf, one nobody types in, whose font is a subset, and
//    pdfa-2u-form-showcase.pdf, the form fixture, whose fields are in three fonts. pdfa-3a.pdf, pdfa-3b.pdf and pdfa-3u.pdf,
//    the three fixtures at the levels of part 3, must declare PDF/A-3a, PDF/A-3b and PDF/A-3u, and
//    pdfa-3b-facturx.pdf, a Factur-X invoice that carries its XML and six other files, PDF/A-3b. pdfa-2b-linearized.pdf
//    and pdfa-3b-linearized.pdf, the 2b fixture linearized, must declare PDF/A-2b and PDF/A-3b. pdfa-2a-pdfua-1.pdf
//    and pdfa-3a-pdfua-1.pdf, the PDF/UA fixture at level a, must declare PDF/A-2a or PDF/A-3a and PDF/UA-1. The
//    stamped files must stay what they were, with the attribution line of an unlicensed stamp and its link, which a
//    tagged file doesn't get: stamp-pdfa-2a.pdf, stamp-pdfa-2b.pdf, stamp-pdfa-2u.pdf and stamp-pdfa-3b.pdf, Lpdf's
//    fixtures stamped with a transparent PNG and a 16-bit one, PDF/A-2a, PDF/A-2b, PDF/A-2u and PDF/A-3b (the 2b
//    fixture rendered at 3b), and stamp-pdfa-1b-*.pdf, the PDF/A-1b files of veraPDF's corpus
//    (test/stamp/verapdf-corpus) stamped with an opaque PNG and a 16-bit one, PDF/A-1b. For
//    PDF/UA: pdfua-1.pdf must declare PDF/UA-1, and pdfua-1-pdfa-2u.pdf both PDF/A-2u and PDF/UA-1, and
//    pdfua-1-toc-links.pdf, a table of contents of the links $toc repeats, pdfua-1-toc.pdf, the
//    fixture with a table of contents on two pages, pdfua-1-ocg.pdf, the fixture with content in optional content
//    groups, pdfua-1-ruling.pdf, the fixture with graph paper on its sections, pdfua-1-svg.pdf, the fixture with an SVG picture, pdfua-1-references.pdf, a report whose
//    text refers to its pages, and stamp-pdfua-1.pdf, the fixture
//    stamped without a license key, PDF/UA-1. None may break a rule;
//  - qpdf --check finds no syntax or stream error, and on a linearized sample qpdf --check-linearization finds no
//    linearization error.
//
// The samples come from the core's own tests:
//   LPDF_PDFA_OUT=<folder> cargo test --manifest-path src/core/Cargo.toml --lib writes_pdfa_samples_for_the_external_check
//   LPDF_PDFUA_OUT=<folder> cargo test --manifest-path src/core/Cargo.toml --lib writes_pdfua_samples_for_the_external_check
//
// Usage: node scripts/check-pdfa.mjs <folder> [pdfa|pdfua]     the samples of PDF/A (the default) or of PDF/UA; list
//        the failures, exit 1 if any. Needs Docker, which runs veraPDF's image (VERAPDF_IMAGE, verapdf/cli:v1.30.2 by
//        default), and qpdf on the PATH (`apt install qpdf`, `brew install qpdf`)

import { spawnSync } from 'node:child_process';
import path from 'node:path';

const [folder, standard = 'pdfa'] = process.argv.slice(2);
/** The samples each test writes, and the profiles veraPDF must find in each. */
const SAMPLE_SETS = {
    // writes_pdfa_samples_for_the_external_check
    pdfa: [
        { file: 'pdfa-2a.pdf', profiles: ['PDF/A-2a validation profile'] },
        { file: 'pdfa-2b.pdf', profiles: ['PDF/A-2b validation profile'] },
        { file: 'pdfa-2u.pdf', profiles: ['PDF/A-2u validation profile'] },
        { file: 'pdfa-2u-cff.pdf', profiles: ['PDF/A-2u validation profile'] },
        { file: 'pdfa-2u-cff2.pdf', profiles: ['PDF/A-2u validation profile'] },
        { file: 'pdfa-2u-variable-ttf.pdf', profiles: ['PDF/A-2u validation profile'] },
        { file: 'pdfa-2u-ocg.pdf', profiles: ['PDF/A-2u validation profile'] },
        { file: 'pdfa-2u-ruling.pdf', profiles: ['PDF/A-2u validation profile'] },
        { file: 'pdfa-2u-spot.pdf', profiles: ['PDF/A-2u validation profile'] },
        { file: 'pdfa-2u-svg.pdf', profiles: ['PDF/A-2u validation profile'] },
        { file: 'pdfa-2u-jpeg-png.pdf', profiles: ['PDF/A-2u validation profile'] },
        { file: 'pdfa-2a-form.pdf', profiles: ['PDF/A-2a validation profile'] },
        { file: 'pdfa-2b-form.pdf', profiles: ['PDF/A-2b validation profile'] },
        { file: 'pdfa-2u-form.pdf', profiles: ['PDF/A-2u validation profile'] },
        { file: 'pdfa-3a-form.pdf', profiles: ['PDF/A-3a validation profile'] },
        { file: 'pdfa-3b-form.pdf', profiles: ['PDF/A-3b validation profile'] },
        { file: 'pdfa-3u-form.pdf', profiles: ['PDF/A-3u validation profile'] },
        { file: 'pdfa-2u-form-checks.pdf', profiles: ['PDF/A-2u validation profile'] },
        { file: 'pdfa-2u-form-showcase.pdf', profiles: ['PDF/A-2u validation profile'] },
        { file: 'pdfa-3a.pdf', profiles: ['PDF/A-3a validation profile'] },
        { file: 'pdfa-3b.pdf', profiles: ['PDF/A-3b validation profile'] },
        { file: 'pdfa-3u.pdf', profiles: ['PDF/A-3u validation profile'] },
        { file: 'pdfa-3b-facturx.pdf', profiles: ['PDF/A-3b validation profile'] },
        // Linearized: qpdf's linearization check reads their hint tables back against the file too
        { file: 'pdfa-2b-linearized.pdf', profiles: ['PDF/A-2b validation profile'], linearized: true },
        { file: 'pdfa-3b-linearized.pdf', profiles: ['PDF/A-3b validation profile'], linearized: true },
        { file: 'pdfa-2a-pdfua-1.pdf', profiles: ['PDF/A-2a validation profile', 'PDF/UA-1 validation profile'] },
        { file: 'pdfa-3a-pdfua-1.pdf', profiles: ['PDF/A-3a validation profile', 'PDF/UA-1 validation profile'] },
        // Stamped: Lpdf's own 2a, 2b, 2u and 3b files, and the PDF/A-1b files of veraPDF's corpus
        { file: 'stamp-pdfa-2a.pdf', profiles: ['PDF/A-2a validation profile'] },
        { file: 'stamp-pdfa-2b.pdf', profiles: ['PDF/A-2b validation profile'] },
        { file: 'stamp-pdfa-2u.pdf', profiles: ['PDF/A-2u validation profile'] },
        { file: 'stamp-pdfa-3b.pdf', profiles: ['PDF/A-3b validation profile'] },
        { file: 'stamp-pdfa-1b-6-1-3-t01-pass-a.pdf', profiles: ['PDF/A-1b validation profile'] },
        { file: 'stamp-pdfa-1b-6-1-4-t03-pass-a.pdf', profiles: ['PDF/A-1b validation profile'] },
        { file: 'stamp-pdfa-1b-6-2-3-3-t01-pass-a.pdf', profiles: ['PDF/A-1b validation profile'] },
        { file: 'stamp-pdfa-1b-6-4-t01-pass-a.pdf', profiles: ['PDF/A-1b validation profile'] },
    ],
    // writes_pdfua_samples_for_the_external_check
    pdfua: [
        { file: 'pdfua-1.pdf', profiles: ['PDF/UA-1 validation profile'] },
        { file: 'pdfua-1-pdfa-2u.pdf', profiles: ['PDF/A-2u validation profile', 'PDF/UA-1 validation profile'] },
        { file: 'pdfua-1-toc-links.pdf', profiles: ['PDF/UA-1 validation profile'] },
        { file: 'pdfua-1-toc.pdf', profiles: ['PDF/UA-1 validation profile'] },
        { file: 'pdfua-1-ocg.pdf', profiles: ['PDF/UA-1 validation profile'] },
        { file: 'pdfua-1-ruling.pdf', profiles: ['PDF/UA-1 validation profile'] },
        { file: 'pdfua-1-svg.pdf', profiles: ['PDF/UA-1 validation profile'] },
        { file: 'pdfua-1-references.pdf', profiles: ['PDF/UA-1 validation profile'] },
        // Stamped without a license key: the attribution line is an artifact, with no link
        { file: 'stamp-pdfua-1.pdf', profiles: ['PDF/UA-1 validation profile'] },
    ],
};
const SAMPLES = SAMPLE_SETS[standard];
if (!folder || !SAMPLES) {
    console.error('usage: node scripts/check-pdfa.mjs <folder of samples> [pdfa|pdfua]');
    process.exit(2);
}

const IMAGE = process.env.VERAPDF_IMAGE || 'verapdf/cli:v1.30.2';
const failures = [];

/** Runs a command; a non-zero exit is data here, not an error. */
function run(command, args) {
    const result = spawnSync(command, args, { encoding: 'utf8', maxBuffer: 64 * 1024 * 1024 });
    if (result.error) {
        console.error(`could not run ${command}: ${result.error.message}`);
        process.exit(2);
    }
    return { status: result.status, stdout: result.stdout, output: `${result.stdout}${result.stderr}` };
}

/** veraPDF's report on `file`, with the flavour it detects from the file's own XMP packet. */
function verapdf(file) {
    const mount = `${path.resolve(folder)}:/data:ro`;
    const result = run('docker', [
        'run', '--rm', '--platform', 'linux/amd64', '-v', mount, IMAGE, '--flavour', '0', '--format', 'json',
        `/data/${file}`,
    ]);
    try {
        return JSON.parse(result.stdout).report.jobs[0];
    } catch {
        return { error: result.output.trim() };
    }
}

for (const sample of SAMPLES) {
    const file = path.join(folder, sample.file);
    const job = verapdf(sample.file);
    // A file that declares two standards gets a validation of each.
    const validations = job.validationResult ?? [];
    if (validations.length === 0) {
        failures.push(`${sample.file}: veraPDF gave no validation result: ${job.error ?? JSON.stringify(job.taskException ?? job)}`);
    }
    const declared = validations.map((validation) => validation.profileName).sort();
    if (validations.length > 0 && declared.join(', ') !== [...sample.profiles].sort().join(', ')) {
        failures.push(`${sample.file}: declares ${declared.join(', ')}, expected ${sample.profiles.join(', ')}`);
    }
    sample.checks = 0;
    for (const validation of validations) {
        for (const rule of validation.details.ruleSummaries ?? []) {
            failures.push(
                `${sample.file}: ${validation.profileName} rule ${rule.clause}-${rule.testNumber} failed ${rule.failedChecks} times: ${rule.description}`,
            );
        }
        if (!validation.compliant && (validation.details.ruleSummaries ?? []).length === 0) {
            failures.push(`${sample.file}: veraPDF found it not compliant with ${validation.profileName}`);
        }
        sample.checks += validation.details.passedChecks;
    }

    const checked = run('qpdf', ['--check', file]);
    if (checked.status !== 0) failures.push(`${sample.file}: qpdf --check: ${checked.output.trim()}`);
    if (sample.linearized) {
        const linearization = run('qpdf', ['--check-linearization', file]);
        if (linearization.status !== 0 || !linearization.output.includes('no linearization errors')) {
            failures.push(`${sample.file}: qpdf --check-linearization: ${linearization.output.trim()}`);
        }
    }
}

if (failures.length > 0) {
    console.error(failures.map((failure) => `FAIL ${failure}`).join('\n'));
    process.exit(1);
}
const summary = SAMPLES.map((sample) => `${sample.file} (${sample.checks} checks)`).join(', ');
console.log(`${standard === 'pdfua' ? 'PDF/UA' : 'PDF/A'} check passed with ${IMAGE}: ${summary} meet the standards they declare, and qpdf finds no error`);
