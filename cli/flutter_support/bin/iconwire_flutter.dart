import 'dart:convert';
import 'dart:io';

import 'package:iconwire_flutter/src/project.dart';

Future<void> main() async {
  try {
    final request =
        (jsonDecode(await stdin.transform(utf8.decoder).join()) as Map)
            .cast<String, Object?>();
    final project = await FlutterProject.open(request);
    stdout.writeln(jsonEncode(await project.run()));
  } catch (error) {
    stderr.writeln('Flutter integration: $error');
    exitCode = 1;
  }
}
