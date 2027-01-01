import 'dart:convert';
import 'dart:io';

import 'package:throwback/cli.dart';
import 'package:throwback/throwback.dart';

const binary = '/tmp/target/release/unleech';

void requireSandbox() {
  if (!File('/.dockerenv').existsSync() ||
      !File('/opt/unleech-test-sandbox').existsSync() ||
      Platform.environment['UNLEECH_TEST_SANDBOX'] != '1' ||
      !File(binary).existsSync()) {
    throw StateError('Use ./scripts/test.sh inside the repository');
  }
}

Map<String, dynamic> invoke(
  Replay run,
  Directory home,
  List<String> args, {
  int expected = 0,
}) {
  final result = Process.runSync(
    binary,
    [...args, '--json'],
    environment: {'HOME': home.path},
    includeParentEnvironment: false,
  );
  run.check(
    result.exitCode == expected,
    'exit-${args.first}',
    expected: expected,
    actual: result.exitCode,
  );
  run.check(result.stderr == '', 'unexpected-stderr');
  final report = jsonDecode(result.stdout as String) as Map<String, dynamic>;
  run.check(report['schema_version'] == 1, 'schema');
  return report;
}

Iterable<List<Step>> cases() sync* {
  for (final preview in [false, true]) {
    for (final replace in [false, true]) {
      for (final probe in ['scan', 'undo', 'purge']) {
        for (final finish in ['undo', 'purge']) {
          yield [
            if (preview) {'op': 'preview'},
            {'op': 'clean'},
            if (replace) {'op': 'replace'},
            {'op': 'probe', 'command': probe},
            {'op': 'finish', 'command': finish},
          ];
        }
      }
    }
  }
}

File seed(Directory home) {
  final file = File(
    '${home.path}/.cargo/registry/cache/'
    'index.crates.io-1949cf8c6b5b557f/syn-2.0.70.crate',
  );
  file.parent.createSync(recursive: true);
  file.writeAsStringSync('old');
  file.setLastModifiedSync(DateTime.utc(2020));
  return file;
}

void exercise(Replay run) {
  requireSandbox();
  final home = Directory('/tmp').createTempSync('quality-');
  final source = seed(home);
  String? batch;
  String? content = 'old';
  for (final step in run.steps) {
    switch (step['op']) {
      case 'preview':
        final r = invoke(run, home, ['clean', '--dry-run']);
        run.check(r['eligible_bytes'] == 3, 'preview-size');
      case 'clean':
        final r = invoke(run, home, ['clean', '--yes']);
        run.check(r['stored_bytes'] == 3, 'stored-size');
        batch = r['batch_id'] as String;
        content = null;
      case 'replace':
        if (batch == null) run.invalid('No active batch');
        source.writeAsStringSync('new');
        content = 'new';
      case 'probe':
        if (batch == null) run.invalid('No active batch');
        final command = step['command'];
        if (command == 'scan') {
          final r = invoke(run, home, ['scan']);
          run.check(r['total_bytes'] == 0, 'rescan');
        } else {
          recover(run, home, batch, command, content != null, true);
        }
      case 'finish':
        if (batch == null) run.invalid('No active batch');
        final command = step['command'];
        final conflict = recover(
          run,
          home,
          batch,
          command,
          content != null,
          false,
        );
        if (!conflict) {
          if (command == 'undo') content = 'old';
          batch = null;
        }
      default:
        run.invalid('Unknown action');
    }
    final actual = source.existsSync() ? source.readAsStringSync() : null;
    run.check(
      actual == content,
      'source-content',
      expected: content,
      actual: actual,
    );
    final ids = invoke(run, home, ['history'])['batches'] as List;
    run.check(
      batch == null ? ids.isEmpty : ids.length == 1 && ids.first == batch,
      'batch-history',
    );
  }
}

bool recover(
  Replay run,
  Directory home,
  String batch,
  Object? command,
  bool replaced,
  bool preview,
) {
  if (command != 'undo' && command != 'purge') run.invalid('Unknown action');
  final conflict = replaced && command == 'undo';
  final r = invoke(run, home, [
    command as String,
    batch,
    preview ? '--dry-run' : '--yes',
  ], expected: conflict ? 1 : 0);
  run.check(r['bytes'] == (conflict ? 0 : 3), 'recovery-size');
  return conflict;
}

Future<void> main(List<String> args) async {
  requireSandbox();
  exitCode = await runThrowback(args, [
    Scenario(
      id: 'recovery',
      invariant: 'preserve-replacements-and-batch-history',
      requireCheck: true,
      cases: cases,
      run: exercise,
    ),
  ]);
}
