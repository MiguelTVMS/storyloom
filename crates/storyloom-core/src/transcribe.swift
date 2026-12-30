import Foundation
import Speech

let args = CommandLine.arguments
guard args.count >= 3 else {
    fputs("usage: transcribe <audio> <out>\n", stderr)
    exit(2)
}
let audio = URL(fileURLWithPath: args[1])
let out = URL(fileURLWithPath: args[args.count - 1])
let localeId = args.count > 3 ? args[2] : "en-US"
func write(_ text: String) {
    try? text.write(to: out, atomically: true, encoding: .utf8)
}
func wait(_ sem: DispatchSemaphore, seconds: Double) -> Bool {
    let end = Date().addingTimeInterval(seconds)
    while true {
        if sem.wait(timeout: .now()) == .success {
            return true
        }
        if Date() >= end {
            return false
        }
        RunLoop.current.run(mode: .default, before: Date().addingTimeInterval(0.05))
    }
}
let sem = DispatchSemaphore(value: 0)
var auth = SFSpeechRecognizer.authorizationStatus()
if auth == .notDetermined {
    SFSpeechRecognizer.requestAuthorization { status in
        auth = status
        sem.signal()
    }
    _ = wait(sem, seconds: 60)
}
guard auth == .authorized else {
    write("speech recognition is not authorized")
    exit(3)
}
guard let recognizer = SFSpeechRecognizer(locale: Locale(identifier: localeId)), recognizer.isAvailable else {
    write("speech recognizer unavailable")
    exit(4)
}
let request = SFSpeechURLRecognitionRequest(url: audio)
request.shouldReportPartialResults = false
if recognizer.supportsOnDeviceRecognition {
    request.requiresOnDeviceRecognition = true
}
let done = DispatchSemaphore(value: 0)
var text = ""
var failed = ""
recognizer.recognitionTask(with: request) { result, error in
    if let error = error {
        let code = error as NSError
        if code.code == 1110 || error.localizedDescription.lowercased().contains("no speech") {
            done.signal()
            return
        }
        failed = error.localizedDescription
        done.signal()
        return
    }
    if let result = result, result.isFinal {
        text = result.bestTranscription.formattedString
        done.signal()
    }
}
if !wait(done, seconds: 60) {
    failed = "speech recognition timed out"
}
if !failed.isEmpty {
    write("speech error: \(failed)")
    exit(5)
}
write(text)
print(text)
