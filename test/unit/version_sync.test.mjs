// The update notice compares APP_VERSION with the release tag, so a file left on an old number would offer people the
// version they already have. Every place that carries the release number must agree.
import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { load } from './extract.mjs';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const read = f => fs.readFileSync(path.join(root, f), 'utf8');
const json = f => JSON.parse(read(f)).version;

test('every release number matches package.json', () => {
  const v = json('package.json');
  assert.equal(read('chromasmith-22.html').match(/^const APP_VERSION='([^']+)'/m)?.[1], v, 'APP_VERSION');
  assert.equal(json('package-lock.json'), v, 'package-lock.json');
  assert.equal(json('desktop/package.json'), v, 'desktop/package.json');
  assert.equal(json('desktop/src-tauri/tauri.conf.json'), v, 'tauri.conf.json');
  assert.equal(read('android/app/build.gradle').match(/versionName "([^"]+)"/)?.[1], v, 'Android versionName');
  const ios = [...read('ios/App/App.xcodeproj/project.pbxproj').matchAll(/MARKETING_VERSION = ([^;]+);/g)].map(m => m[1]);
  assert.ok(ios.length > 0 && ios.every(x => x === v), 'iOS MARKETING_VERSION');
});

test('a release is offered only when its number is higher', () => {
  const { csVersionNewer: newer } = load(['csVersionNewer']);
  assert.equal(newer('v1.2.12', '1.2.11'), true);
  assert.equal(newer('v1.3', '1.2.11'), true);
  assert.equal(newer('v1.2.9', '1.2.11'), false);
  assert.equal(newer('v1.2.12', '1.2.12'), false);
  assert.equal(newer('v1.2.11', '1.2.12'), false, 'a newer build is not offered the older release');
  assert.equal(newer('nightly', '1.2.12'), false);
  assert.equal(newer(undefined, '1.2.12'), false);
});
