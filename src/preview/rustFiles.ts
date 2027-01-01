import cargoToml from '../../Cargo.toml?raw';
import cargoAuditToml from '../../.cargo/audit.toml?raw';
import buildRs from '../../build.rs?raw';
import libRs from '../lib.rs?raw';
import mainRs from '../main.rs?raw';
import errorRs from '../error.rs?raw';
import typesRs from '../types.rs?raw';
import imagingRs from '../imaging.rs?raw';
import archiveRs from '../archive.rs?raw';
import pipelineRs from '../pipeline.rs?raw';
import menuRs from '../menu.rs?raw';
import macosOpenRs from '../macos_open.rs?raw';
import i18nModRs from '../i18n/mod.rs?raw';
import i18nLocalesARs from '../i18n/locales_a.rs?raw';
import i18nLocalesBRs from '../i18n/locales_b.rs?raw';
import appModRs from '../app/mod.rs?raw';
import appThemeRs from '../app/theme.rs?raw';
import appDialogsRs from '../app/dialogs.rs?raw';
import appConsoleRs from '../app/console.rs?raw';
import appFlagsRs from '../app/flags.rs?raw';
import readmeMd from '../../README.md?raw';
import changelogMd from '../../CHANGELOG.md?raw';
import skillMd from '../../SKILL.md?raw';
import userGuideMd from '../../USER_GUIDE.md?raw';
import appTestsRs from '../../tests/app_tests.rs?raw';
import archiveTestsRs from '../../tests/archive_tests.rs?raw';
import i18nTestsRs from '../../tests/i18n_tests.rs?raw';
import imagingTestsRs from '../../tests/imaging_tests.rs?raw';
import pipelineTestsRs from '../../tests/pipeline_tests.rs?raw';
import typesTestsRs from '../../tests/types_tests.rs?raw';
import corpusTestsRs from '../../tests/corpus_tests.rs?raw';
import rarTestsRs from '../../tests/rar_tests.rs?raw';
import errorTestsRs from '../../tests/error_tests.rs?raw';
import propertyTestsRs from '../../tests/property_tests.rs?raw';
import cb7CbtTestsRs from '../../tests/cb7_cbt_tests.rs?raw';
import corpusMd from '../../tests/corpus/CORPUS.md?raw';
import corpusLicenseMd from '../../tests/corpus/LICENSE-CORPUS.md?raw';
import ciYml from '../../.github/workflows/ci.yml?raw';
import releaseYml from '../../.github/workflows/release.yml?raw';
import checkVersionSyncSh from '../../scripts/check-version-sync.sh?raw';
import buildAppimageSh from '../../scripts/build-appimage.sh?raw';
import buildUniversalSh from '../../scripts/build-universal.sh?raw';
import buildWindowsPs1 from '../../scripts/build-windows.ps1?raw';

export interface RepoFileEntry {
  path: string;
  group: 'Rust Core' | 'Rust GUI' | 'Documentation' | 'Build';
  content: string;
}

export const REPO_FILES: RepoFileEntry[] = [
  { path: 'Cargo.toml', group: 'Build', content: cargoToml },
  { path: '.cargo/audit.toml', group: 'Build', content: cargoAuditToml },
  { path: 'build.rs', group: 'Build', content: buildRs },
  { path: '.github/workflows/ci.yml', group: 'Build', content: ciYml },
  { path: '.github/workflows/release.yml', group: 'Build', content: releaseYml },
  { path: 'scripts/check-version-sync.sh', group: 'Build', content: checkVersionSyncSh },
  { path: 'scripts/build-appimage.sh', group: 'Build', content: buildAppimageSh },
  { path: 'scripts/build-universal.sh', group: 'Build', content: buildUniversalSh },
  { path: 'scripts/build-windows.ps1', group: 'Build', content: buildWindowsPs1 },
  { path: 'src/lib.rs', group: 'Rust Core', content: libRs },
  { path: 'src/main.rs', group: 'Rust Core', content: mainRs },
  { path: 'src/error.rs', group: 'Rust Core', content: errorRs },
  { path: 'src/types.rs', group: 'Rust Core', content: typesRs },
  { path: 'src/imaging.rs', group: 'Rust Core', content: imagingRs },
  { path: 'src/archive.rs', group: 'Rust Core', content: archiveRs },
  { path: 'src/pipeline.rs', group: 'Rust Core', content: pipelineRs },
  { path: 'src/menu.rs', group: 'Rust Core', content: menuRs },
  { path: 'src/macos_open.rs', group: 'Rust Core', content: macosOpenRs },
  { path: 'src/i18n/mod.rs', group: 'Rust Core', content: i18nModRs },
  { path: 'src/i18n/locales_a.rs', group: 'Rust Core', content: i18nLocalesARs },
  { path: 'src/i18n/locales_b.rs', group: 'Rust Core', content: i18nLocalesBRs },
  { path: 'tests/app_tests.rs', group: 'Rust Core', content: appTestsRs },
  { path: 'tests/archive_tests.rs', group: 'Rust Core', content: archiveTestsRs },
  { path: 'tests/i18n_tests.rs', group: 'Rust Core', content: i18nTestsRs },
  { path: 'tests/imaging_tests.rs', group: 'Rust Core', content: imagingTestsRs },
  { path: 'tests/pipeline_tests.rs', group: 'Rust Core', content: pipelineTestsRs },
  { path: 'tests/types_tests.rs', group: 'Rust Core', content: typesTestsRs },
  { path: 'tests/corpus_tests.rs', group: 'Rust Core', content: corpusTestsRs },
  { path: 'tests/cb7_cbt_tests.rs', group: 'Rust Core', content: cb7CbtTestsRs },
  { path: 'tests/rar_tests.rs', group: 'Rust Core', content: rarTestsRs },
  { path: 'tests/error_tests.rs', group: 'Rust Core', content: errorTestsRs },
  { path: 'tests/property_tests.rs', group: 'Rust Core', content: propertyTestsRs },
  { path: 'src/app/mod.rs', group: 'Rust GUI', content: appModRs },
  { path: 'src/app/theme.rs', group: 'Rust GUI', content: appThemeRs },
  { path: 'src/app/dialogs.rs', group: 'Rust GUI', content: appDialogsRs },
  { path: 'src/app/console.rs', group: 'Rust GUI', content: appConsoleRs },
  { path: 'src/app/flags.rs', group: 'Rust GUI', content: appFlagsRs },
  { path: 'README.md', group: 'Documentation', content: readmeMd },
  { path: 'CHANGELOG.md', group: 'Documentation', content: changelogMd },
  { path: 'SKILL.md', group: 'Documentation', content: skillMd },
  { path: 'USER_GUIDE.md', group: 'Documentation', content: userGuideMd },
  { path: 'tests/corpus/CORPUS.md', group: 'Documentation', content: corpusMd },
  { path: 'tests/corpus/LICENSE-CORPUS.md', group: 'Documentation', content: corpusLicenseMd },
];
